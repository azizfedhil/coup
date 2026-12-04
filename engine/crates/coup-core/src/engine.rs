//! The state machine. Extracted from `coup_online.js` (`_onlineCoup*` functions).
//!
//! Design differences from the JS original (details in docs/RULES.md):
//! * Server-authoritative: clients send [`Command`]s, never state.
//! * One [`Phase`] at a time instead of a pile of nullable `pending*` fields.
//! * `apply` works on a clone, so a rejected command can never leave a half-mutated
//!   state behind.
//! * Time is injected (`now_ms`), randomness is injected ([`Rng`]) => deterministic,
//!   replayable, testable.
//! * Every decision window has a timeout and an automatic default.

use crate::rng::{self, Rng};
use crate::rules::*;
use crate::types::*;

// ─────────────────────────────────────────────────────────────
// Public API on GameState
// ─────────────────────────────────────────────────────────────

impl GameState {
    /// Start a new game. Players are seated in the given order; the first turn goes
    /// to a random seat (like the original).
    pub fn new<R: Rng + ?Sized>(
        players: Vec<NewPlayer>,
        config: Config,
        now_ms: u64,
        rng: &mut R,
    ) -> Result<GameState, CoupError> {
        let n = players.len();
        if n < MIN_PLAYERS || n > MAX_PLAYERS {
            return Err(CoupError::InvalidConfig {
                reason: format!("player count must be {}..={}", MIN_PLAYERS, MAX_PLAYERS),
            });
        }
        for (i, p) in players.iter().enumerate() {
            if players[..i].iter().any(|q| q.id == p.id) {
                return Err(CoupError::InvalidConfig { reason: "duplicate player id".into() });
            }
        }
        let roles = match &config.fixed_roles {
            Some(r) => {
                if !validate_roles(r) {
                    return Err(CoupError::InvalidConfig { reason: "invalid fixed_roles".into() });
                }
                r.clone()
            }
            None => select_roles(rng),
        };
        let mut deck: Vec<Role> = Vec::with_capacity(roles.len() * DECK_COPIES);
        for &r in &roles {
            for _ in 0..DECK_COPIES {
                deck.push(r);
            }
        }
        rng::shuffle(rng, &mut deck);

        let mut seated = Vec::with_capacity(n);
        for np in players {
            let mut hand = Vec::with_capacity(STARTING_CARDS);
            for _ in 0..STARTING_CARDS {
                let role = deck.pop().ok_or(CoupError::InvalidConfig { reason: "deck too small".into() })?;
                hand.push(Card { role, lost: false });
            }
            seated.push(Player {
                id: np.id,
                name: np.name,
                is_bot: np.is_bot,
                coins: STARTING_COINS,
                hand,
            });
        }
        let turn_index = rng::below(rng, n);
        let deadline = now_ms + config.action_seconds as u64 * 1000;
        Ok(GameState {
            config,
            roles_in_play: roles,
            deck,
            players: seated,
            turn_index,
            bank_coins: BANK_BASE.saturating_sub(STARTING_COINS * n as u32),
            tax_assignments: Vec::new(),
            phase: Phase::AwaitingAction,
            phase_id: 1,
            deadline_ms: Some(deadline),
            revision: 0,
        })
    }

    /// Apply a player's command. On `Err` the state is untouched.
    ///
    /// `expected_phase`: pass the `phase_id` the client was looking at to reject stale
    /// clicks (e.g. "Challenge" arriving after the window already closed).
    pub fn apply<R: Rng + ?Sized>(
        &mut self,
        player: &str,
        cmd: Command,
        expected_phase: Option<u64>,
        now_ms: u64,
        rng: &mut R,
    ) -> Result<Vec<Event>, CoupError> {
        if let Some(p) = expected_phase {
            if p != self.phase_id {
                return Err(CoupError::StalePhase);
            }
        }
        let mut work = self.clone();
        let events = {
            let mut e = Engine::new(&mut work, rng, now_ms);
            e.command(player, cmd)?;
            e.finish()
        };
        work.revision += 1;
        *self = work;
        Ok(events)
    }

    /// Advance timers. Call this periodically (e.g. every 250-500 ms) on the server.
    /// Returns no events (and does not bump `revision`) if nothing was due.
    pub fn tick<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R) -> Vec<Event> {
        let due = match self.deadline_ms {
            Some(d) => now_ms >= d,
            None => false,
        };
        if !due || self.is_over() {
            return Vec::new();
        }
        let mut work = self.clone();
        let events = {
            let mut e = Engine::new(&mut work, rng, now_ms);
            e.timeout();
            e.finish()
        };
        work.revision += 1;
        *self = work;
        events
    }
}

// ─────────────────────────────────────────────────────────────
// Engine internals
// ─────────────────────────────────────────────────────────────

pub(crate) struct Engine<'a, R: Rng + ?Sized> {
    pub s: &'a mut GameState,
    pub rng: &'a mut R,
    pub now: u64,
    pub ev: Vec<Event>,
    /// Set by `mark_loss` when a player is eliminated with coins and Lawyer is in play;
    /// consumed by `continue_after_loss` (always called right after).
    estate_seed: Option<(PlayerId, u32)>,
}

impl<'a, R: Rng + ?Sized> Engine<'a, R> {
    pub(crate) fn new(s: &'a mut GameState, rng: &'a mut R, now: u64) -> Self {
        Engine { s, rng, now, ev: Vec::new(), estate_seed: None }
    }

    pub(crate) fn finish(self) -> Vec<Event> {
        self.ev
    }

    // ── small helpers ────────────────────────────────────────

    fn push(&mut self, e: Event) {
        self.ev.push(e);
    }

    fn idx(&self, id: &str) -> Option<usize> {
        self.s.players.iter().position(|p| p.id == id)
    }

    fn alive_i(&self, i: usize) -> bool {
        self.s.players[i].is_alive()
    }

    fn alive_ids(&self) -> Vec<PlayerId> {
        self.s.players.iter().filter(|p| p.is_alive()).map(|p| p.id.clone()).collect()
    }

    fn alive_count(&self) -> usize {
        self.s.players.iter().filter(|p| p.is_alive()).count()
    }

    fn has_role(&self, role: Role) -> bool {
        self.s.roles_in_play.contains(&role)
    }

    fn th(&self) -> Thresholds {
        thresholds(self.s.config.extended_mode)
    }

    fn id_of(&self, i: usize) -> PlayerId {
        self.s.players[i].id.clone()
    }

    fn enter(&mut self, phase: Phase, secs: Option<u32>) {
        self.s.phase_id += 1;
        self.s.phase = phase;
        self.s.deadline_ms = secs.map(|s| self.now + s as u64 * 1000);
    }

    fn enter_response(&mut self, p: Pending) {
        let secs = self.s.config.response_seconds;
        self.enter(Phase::Response(p), Some(secs));
    }

    fn enter_decision(&mut self, phase: Phase) {
        let secs = self.s.config.decision_seconds;
        self.enter(phase, Some(secs));
    }

    fn pending(&self) -> Result<Pending, CoupError> {
        match &self.s.phase {
            Phase::Response(p) => Ok(p.clone()),
            _ => Err(CoupError::WrongPhase),
        }
    }

    // ── coins (bank is informational: it never limits gains, like the original) ──

    fn gain_from_bank(&mut self, i: usize, n: u32) {
        if n == 0 {
            return;
        }
        self.s.players[i].coins += n;
        self.s.bank_coins = self.s.bank_coins.saturating_sub(n);
        let to = self.id_of(i);
        self.push(Event::CoinsMoved { from: None, to: Some(to), amount: n });
    }

    fn pay_to_bank(&mut self, i: usize, n: u32) {
        if n == 0 {
            return;
        }
        let have = self.s.players[i].coins;
        let amt = n.min(have);
        self.s.players[i].coins = have - amt;
        self.s.bank_coins += amt;
        let from = self.id_of(i);
        self.push(Event::CoinsMoved { from: Some(from), to: None, amount: amt });
    }

    /// Move up to `n` coins; returns the amount actually moved.
    fn transfer(&mut self, from: usize, to: usize, n: u32) -> u32 {
        if from == to {
            return 0;
        }
        let amt = n.min(self.s.players[from].coins);
        if amt == 0 {
            return 0;
        }
        self.s.players[from].coins -= amt;
        self.s.players[to].coins += amt;
        let f = self.id_of(from);
        let t = self.id_of(to);
        self.push(Event::CoinsMoved { from: Some(f), to: Some(t), amount: amt });
        amt
    }

    // ── cards ────────────────────────────────────────────────

    /// A proven claim: the card is shuffled back into the deck and a random card
    /// is dealt in its place (so the claimant's hand stays hidden).
    fn prove_and_replace(&mut self, i: usize, role: Role) {
        let slot = match self.s.players[i].hand.iter().position(|c| !c.lost && c.role == role) {
            Some(k) => k,
            None => return,
        };
        self.s.deck.push(role);
        rng::shuffle(self.rng, &mut self.s.deck);
        let new_role = self.s.deck.pop().unwrap_or(role);
        self.s.players[i].hand[slot].role = new_role;
    }

    // ── turn flow ────────────────────────────────────────────

    fn check_game_over(&mut self) -> bool {
        if matches!(self.s.phase, Phase::GameOver { .. }) {
            return true;
        }
        let alive: Vec<usize> =
            (0..self.s.players.len()).filter(|&i| self.alive_i(i)).collect();
        if alive.len() <= 1 {
            let winner = alive.first().map(|&i| self.id_of(i));
            self.enter(Phase::GameOver { winner: winner.clone() }, None);
            self.push(Event::GameOver { winner });
            true
        } else {
            false
        }
    }

    fn next_turn(&mut self) {
        if self.check_game_over() {
            return;
        }
        let n = self.s.players.len();
        let mut idx = self.s.turn_index;
        for _ in 0..n {
            idx = (idx + 1) % n;
            if self.alive_i(idx) {
                self.s.turn_index = idx;
                // The Customs Officer's tax lasts until the start of their next turn.
                self.s.tax_assignments.retain(|t| t.officer_turn_index != idx);
                let secs = self.s.config.action_seconds;
                self.enter(Phase::AwaitingAction, Some(secs));
                let player = self.id_of(idx);
                self.push(Event::TurnStarted { player });
                return;
            }
        }
    }

    // ── losing influence ─────────────────────────────────────

    /// Returns false if the player has no live cards.
    fn request_loss(&mut self, id: &str, reason: LossReason, next: Next) -> bool {
        let i = match self.idx(id) {
            Some(i) => i,
            None => return false,
        };
        let live = self.s.players[i].live_slots();
        if live.is_empty() {
            return false;
        }
        if live.len() == 1 {
            self.mark_loss(i, live[0]);
            self.continue_after_loss(next);
            return true;
        }
        self.enter_decision(Phase::Loss(PendingLoss { player: id.to_string(), reason, next }));
        true
    }

    fn mark_loss(&mut self, i: usize, slot: usize) {
        let role = self.s.players[i].hand[slot].role;
        self.s.players[i].hand[slot].lost = true;
        let out = !self.alive_i(i);
        let id = self.id_of(i);
        self.push(Event::CardLost { player: id.clone(), role, out });
        if out {
            self.push(Event::PlayerEliminated { player: id.clone() });
            // Customs Officer eliminated => their tax disappears.
            self.s.tax_assignments.retain(|t| t.officer != id);
            // Lawyer: coins are locked now so they can't be spent/stolen before the claim resolves.
            let coins = self.s.players[i].coins;
            if coins > 0 && self.has_role(Role::Lawyer) {
                self.s.players[i].coins = 0;
                self.estate_seed = Some((id, coins));
            }
        }
    }

    fn continue_after_loss(&mut self, next: Next) {
        if self.alive_count() <= 1 {
            self.estate_seed = None;
            self.check_game_over();
            return;
        }
        if let Some((eliminated, coins)) = self.estate_seed.take() {
            self.push(Event::EstateOpened { eliminated: eliminated.clone(), coins });
            self.enter_decision(Phase::EstateClaim(PendingEstate {
                eliminated,
                coins,
                passed: Vec::new(),
                then: next,
            }));
            return;
        }
        self.run_next(next);
    }

    fn run_next(&mut self, next: Next) {
        match next {
            Next::NextTurn => self.next_turn(),
            Next::ApplyAction { action, target, tax_role } => {
                self.apply_action(action, target, tax_role)
            }
            Next::ResumeBlock { pending } => {
                let mut p = *pending;
                p.claim = None; // challenge window is closed, only blocking remains
                p.passes.clear();
                self.enter_response(p);
            }
            Next::AcceptDeflect { pending, already_proven } => {
                self.accept_deflect(*pending, already_proven)
            }
            Next::BlockStands { pending } => self.block_stands(*pending),
            Next::ApplyLoss { target, reason } => {
                if !self.request_loss(&target, reason, Next::NextTurn) {
                    self.next_turn();
                }
            }
            Next::ApplyReactiveTax { claimant, from, amount, then } => {
                if let (Some(ci), Some(fi)) = (self.idx(&claimant), self.idx(&from)) {
                    let got = self.transfer(fi, ci, amount);
                    self.push(Event::ReactiveTaxClaimed { claimant, from, amount: got });
                }
                self.run_next(*then);
            }
            Next::ApplyEstate { claimant, eliminated, coins, then } => {
                self.apply_estate(claimant, eliminated, coins, *then)
            }
        }
    }

    // ── resolving actions ────────────────────────────────────

    /// Applies a (possibly challenged/blocked) turn action. The actor is always the
    /// current turn player.
    fn apply_action(&mut self, action: Action, target: Option<PlayerId>, tax_role: Option<Role>) {
        let a = self.s.turn_index;
        let actor_id = self.id_of(a);

        let ti = if needs_target(action) {
            let found = target
                .as_deref()
                .and_then(|id| self.idx(id))
                .filter(|&i| self.alive_i(i));
            match found {
                Some(i) => i,
                None => {
                    self.push(Event::ActionFizzled { actor: actor_id, action });
                    self.next_turn();
                    return;
                }
            }
        } else {
            a
        };
        let target_id = if needs_target(action) { Some(self.id_of(ti)) } else { None };

        match action {
            Action::Income => self.gain_from_bank(a, 1),
            Action::ForeignAid => self.gain_from_bank(a, 2),
            Action::Tax => self.gain_from_bank(a, 3),
            Action::BureaucratTax => {
                // Take 3 from the bank, keep 2, give 1 to the chosen player.
                self.gain_from_bank(a, 2);
                self.gain_from_bank(ti, 1);
            }
            Action::SpeculatorGamble => {
                let gain = self.s.players[a].coins.min(SPECULATOR_CAP);
                self.gain_from_bank(a, gain);
            }
            Action::Exchange => {
                self.request_exchange(a, 2);
                return;
            }
            Action::InquireExchange => {
                self.request_exchange(a, 1);
                return;
            }
            Action::InquireInspect => {
                let live = self.s.players[ti].live_slots();
                if let Some(&slot) = rng::pick(self.rng, &live) {
                    let revealed = self.s.players[ti].hand[slot].role;
                    self.enter_decision(Phase::Inspect(PendingInspect {
                        actor: actor_id,
                        target: self.id_of(ti),
                        revealed,
                        target_hand_index: slot,
                    }));
                    return;
                }
            }
            Action::JesterDisorder => {
                if let Some(drawn) = self.s.deck.pop() {
                    let live = self.s.players[ti].live_slots();
                    match rng::pick(self.rng, &live).copied() {
                        Some(slot) => {
                            let trole = self.s.players[ti].hand[slot].role;
                            self.enter_decision(Phase::JesterSwap(PendingJester {
                                actor: actor_id,
                                target: self.id_of(ti),
                                temps: vec![
                                    JesterTemp { role: drawn, source: TempSource::Deck },
                                    JesterTemp {
                                        role: trole,
                                        source: TempSource::Target { hand_index: slot },
                                    },
                                ],
                            }));
                            return;
                        }
                        None => self.s.deck.push(drawn),
                    }
                }
            }
            Action::SocialistShare => {
                let opponents: Vec<PlayerId> = (0..self.s.players.len())
                    .filter(|&i| i != a && self.alive_i(i))
                    .map(|i| self.id_of(i))
                    .collect();
                if !opponents.is_empty() {
                    self.enter_decision(Phase::SocialistShare(PendingSocialist {
                        actor: actor_id,
                        stage: SocialistStage::Opponents,
                        opponents,
                        choices: Vec::new(),
                        pool: Vec::new(),
                        must_keep: 0,
                    }));
                    return;
                }
            }
            Action::Steal | Action::Invoice => {
                self.transfer(ti, a, STEAL_AMOUNT);
            }
            Action::TaxAssignment => {
                let role = tax_role.unwrap_or(Role::Assassin);
                let officer = actor_id.clone();
                self.s.tax_assignments.retain(|t| t.officer != officer);
                self.s.tax_assignments.push(TaxAssignment {
                    role,
                    officer: officer.clone(),
                    officer_turn_index: self.s.turn_index,
                });
                self.push(Event::TaxAssigned { officer, role });
            }
            Action::Assassinate => {
                let tid = self.id_of(ti);
                self.push(Event::ActionResolved {
                    actor: actor_id.clone(),
                    action,
                    target: Some(tid.clone()),
                });
                self.strike(actor_id, tid, LossReason::Assassinated, REACTIVE_TAX_ASSASSINATION, ReactiveEvent::Assassination);
                return;
            }
            Action::Coup => {
                let cost = self.th().coup;
                self.pay_to_bank(a, cost);
                let tid = self.id_of(ti);
                self.push(Event::ActionResolved {
                    actor: actor_id.clone(),
                    action,
                    target: Some(tid.clone()),
                });
                self.strike(actor_id, tid, LossReason::Couped, REACTIVE_TAX_COUP, ReactiveEvent::Coup);
                return;
            }
        }
        self.push(Event::ActionResolved { actor: actor_id, action, target: target_id });
        self.next_turn();
    }

    /// Assassination / Coup landing: Customs Officer may react first, then the victim loses a card.
    fn strike(
        &mut self,
        actor: PlayerId,
        victim: PlayerId,
        reason: LossReason,
        tax_amount: u32,
        event: ReactiveEvent,
    ) {
        if self.has_role(Role::CustomsOfficer) {
            let then = Next::ApplyLoss { target: victim, reason };
            self.open_reactive_tax(event, actor, tax_amount, then);
            return;
        }
        if !self.request_loss(&victim, reason, Next::NextTurn) {
            self.next_turn();
        }
    }

    fn request_exchange(&mut self, i: usize, draw: usize) {
        let live = self.s.players[i].live_slots();
        if live.is_empty() {
            self.next_turn();
            return;
        }
        let mut pool: Vec<PoolCard> = live
            .iter()
            .map(|&k| PoolCard { role: self.s.players[i].hand[k].role, hand_index: Some(k) })
            .collect();
        for _ in 0..draw.min(self.s.deck.len()) {
            if let Some(role) = self.s.deck.pop() {
                pool.push(PoolCard { role, hand_index: None });
            }
        }
        let player = self.id_of(i);
        self.enter_decision(Phase::Exchange(PendingExchange { player, keep: live.len(), pool }));
    }

    // ── Lawyer estate ────────────────────────────────────────

    fn apply_estate(&mut self, claimant: PlayerId, eliminated: PlayerId, coins: u32, then: Next) {
        if let Some(ci) = self.idx(&claimant) {
            if self.s.players[ci].holds(Role::Lawyer) {
                self.prove_and_replace(ci, Role::Lawyer);
            }
            self.s.players[ci].coins += coins;
            self.push(Event::EstateClaimed {
                claimant: claimant.clone(),
                eliminated,
                coins,
            });
            // The Lawyer inherits the coins but pays with an influence.
            if self.request_loss(&claimant, LossReason::EstateInheritance, then.clone()) {
                return;
            }
        }
        self.run_next(then);
    }

    // ── Customs Officer reactive tax ─────────────────────────

    fn open_reactive_tax(&mut self, event: ReactiveEvent, actor: PlayerId, amount: u32, then: Next) {
        self.push(Event::ReactiveTaxOpened { actor: actor.clone(), event, amount });
        let secs = self.s.config.response_seconds;
        self.enter(
            Phase::ReactiveTax(PendingReactiveTax {
                event,
                actor,
                amount,
                responded: Vec::new(),
                claimed_by: None,
                then,
            }),
            Some(secs),
        );
    }

    fn finish_reactive_tax(&mut self, rt: PendingReactiveTax) {
        match rt.claimed_by {
            Some(claimant) => {
                self.enter_response(Pending {
                    stage: Stage::Action,
                    kind: PendingKind::ReactiveTax {
                        original_actor: rt.actor,
                        amount: rt.amount,
                        then: rt.then,
                    },
                    actor: claimant,
                    claim: Some(Role::CustomsOfficer),
                    blockable: true,
                    block_roles: vec![Role::CustomsOfficer],
                    passes: Vec::new(),
                    block: None,
                    deflect: None,
                    can_deflect: false,
                });
            }
            None => self.run_next(rt.then),
        }
    }

    // ── block / deflect resolution ───────────────────────────

    /// A block was accepted (everyone passed, or the block was challenged and proven).
    fn block_stands(&mut self, p: Pending) {
        let bi = match p.block.clone() {
            Some(b) => b,
            None => {
                self.next_turn();
                return;
            }
        };
        self.push(Event::BlockStands { blocker: bi.blocker.clone(), role: bi.role });
        match p.kind.clone() {
            PendingKind::Action { action: Action::Assassinate, .. }
                if bi.role == Role::Contessa && self.has_role(Role::CustomsOfficer) =>
            {
                self.open_reactive_tax(
                    ReactiveEvent::ContessaBlock,
                    p.actor.clone(),
                    REACTIVE_TAX_CONTESSA_BLOCK,
                    Next::NextTurn,
                );
            }
            PendingKind::ReactiveTax { original_actor, then, .. } => {
                // The tax claim was blocked: it is cancelled.
                self.push(Event::ReactiveTaxCancelled { from: original_actor });
                self.run_next(then);
            }
            _ => self.next_turn(),
        }
    }

    fn accept_deflect(&mut self, p: Pending, already_proven: bool) {
        let d = match p.deflect.clone() {
            Some(d) => d,
            None => {
                self.next_turn();
                return;
            }
        };
        if !already_proven {
            if let Some(di) = self.idx(&d.deflector) {
                if self.s.players[di].holds(Role::Contessa) {
                    self.prove_and_replace(di, Role::Contessa);
                }
            }
        }
        let target_alive = self.idx(&d.target).map(|i| self.alive_i(i)).unwrap_or(false);
        if !target_alive {
            let actor = self.id_of(self.s.turn_index);
            self.push(Event::ActionFizzled { actor, action: Action::Assassinate });
            self.next_turn();
            return;
        }
        self.push(Event::DeflectAccepted {
            deflector: d.deflector.clone(),
            new_target: d.target.clone(),
        });
        self.enter_response(Pending {
            stage: Stage::Action,
            kind: PendingKind::Action {
                action: Action::Assassinate,
                target: Some(d.target),
                tax_role: None,
            },
            actor: p.actor,
            claim: None, // the Assassin claim was already settled/dropped
            blockable: true,
            block_roles: vec![Role::Contessa],
            passes: Vec::new(),
            block: None,
            deflect: None,
            can_deflect: false, // a deflected assassination cannot be deflected again
        });
    }

    /// Everyone has passed (or the timer ran out) on the current response window.
    fn resolve_unanimous(&mut self, p: Pending) {
        match p.stage {
            Stage::Block => self.block_stands(p),
            Stage::Deflect => self.accept_deflect(p, false),
            Stage::Action => match p.kind.clone() {
                PendingKind::Action { action, target, tax_role } => {
                    self.apply_action(action, target, tax_role)
                }
                PendingKind::ReactiveTax { original_actor, amount, then } => {
                    self.run_next(Next::ApplyReactiveTax {
                        claimant: p.actor.clone(),
                        from: original_actor,
                        amount,
                        then: Box::new(then),
                    })
                }
                PendingKind::EstateClaim { eliminated, coins, then } => {
                    self.run_next(Next::ApplyEstate {
                        claimant: p.actor.clone(),
                        eliminated,
                        coins,
                        then: Box::new(then),
                    })
                }
            },
        }
    }

    fn responders(&self, p: &Pending) -> Vec<PlayerId> {
        let claimant = p.claimant();
        self.alive_ids().into_iter().filter(|id| *id != claimant).collect()
    }

    // ─────────────────────────────────────────────────────────
    // Commands
    // ─────────────────────────────────────────────────────────

    pub(crate) fn command(&mut self, player: &str, cmd: Command) -> Result<(), CoupError> {
        if matches!(self.s.phase, Phase::GameOver { .. }) {
            return Err(CoupError::GameOver);
        }
        let pi = self.idx(player).ok_or(CoupError::UnknownPlayer)?;
        if !self.alive_i(pi) {
            return Err(CoupError::NotAlive);
        }
        match cmd {
            Command::TakeAction { action, target, tax_role } => {
                self.cmd_take_action(pi, action, target, tax_role)
            }
            Command::Challenge => self.cmd_challenge(pi),
            Command::Block { role } => self.cmd_block(pi, role),
            Command::ChallengeBlock => self.cmd_challenge_block(pi),
            Command::Pass => self.cmd_pass(pi),
            Command::Deflect { target } => self.cmd_deflect(pi, target),
            Command::ChooseLoss { card_index } => self.cmd_choose_loss(pi, card_index),
            Command::ChooseExchange { pool_indices } => self.cmd_choose_exchange(pi, pool_indices),
            Command::EstateClaim { claim } => self.cmd_estate(pi, claim),
            Command::ReactiveTax { claim } => self.cmd_reactive_tax(pi, claim),
            Command::InspectDecision { force_swap } => self.cmd_inspect(pi, force_swap),
            Command::JesterSwap { keep_temp, replace_hand_index } => {
                self.cmd_jester(pi, keep_temp, replace_hand_index)
            }
            Command::SocialistGive { give } => self.cmd_socialist_give(pi, give),
            Command::SocialistKeep { pool_ids } => self.cmd_socialist_keep(pi, pool_ids),
        }
    }

    fn cmd_take_action(
        &mut self,
        pi: usize,
        action: Action,
        target: Option<PlayerId>,
        tax_role: Option<Role>,
    ) -> Result<(), CoupError> {
        if !matches!(self.s.phase, Phase::AwaitingAction) {
            return Err(CoupError::WrongPhase);
        }
        if pi != self.s.turn_index {
            return Err(CoupError::NotYourTurn);
        }
        if !action_available(action, &self.s.roles_in_play) {
            return Err(CoupError::ActionUnavailable);
        }
        let th = self.th();
        let coins = self.s.players[pi].coins;
        if coins >= th.must_coup && action != Action::Coup {
            return Err(CoupError::MustCoup { threshold: th.must_coup });
        }
        if action == Action::Assassinate && coins < th.assassinate {
            return Err(CoupError::NotEnoughCoins { needed: th.assassinate });
        }
        if action == Action::Coup && coins < th.coup {
            return Err(CoupError::NotEnoughCoins { needed: th.coup });
        }
        let target = if needs_target(action) {
            let t = target.ok_or(CoupError::InvalidTarget)?;
            let ti = self.idx(&t).ok_or(CoupError::InvalidTarget)?;
            if ti == pi || !self.alive_i(ti) {
                return Err(CoupError::InvalidTarget);
            }
            Some(t)
        } else {
            None
        };
        let tax_role = if action == Action::TaxAssignment {
            let r = tax_role.ok_or(CoupError::InvalidChoice)?;
            if !self.has_role(r) {
                return Err(CoupError::InvalidChoice);
            }
            Some(r)
        } else {
            None
        };

        // Customs Officer pre-placed taxes: paid by anyone *claiming* the taxed role,
        // before the claim can be challenged, and never refunded.
        let claim = action_claim(action);
        if let Some(c) = claim {
            let officers = self.s.active_tax_officers(c);
            let total = officers.len() as u32 * CUSTOMS_PRE_TAX;
            let upfront = if action == Action::Assassinate { th.assassinate } else { 0 };
            if total > 0 && coins < total + upfront {
                return Err(CoupError::CannotAffordTax { needed: total + upfront });
            }
            let payer = self.id_of(pi);
            for oi in officers {
                if oi != pi {
                    self.transfer(pi, oi, CUSTOMS_PRE_TAX);
                }
                let officer = self.id_of(oi);
                self.push(Event::CustomsTaxPaid {
                    payer: payer.clone(),
                    officer,
                    amount: CUSTOMS_PRE_TAX,
                });
            }
        }

        let actor_id = self.id_of(pi);
        self.push(Event::ActionDeclared {
            actor: actor_id.clone(),
            action,
            target: target.clone(),
            claim,
        });
        let roles = block_roles(action, &self.s.roles_in_play);
        let blockable = !roles.is_empty();
        if claim.is_none() && !blockable {
            self.apply_action(action, target, tax_role);
            return Ok(());
        }
        if action == Action::Assassinate {
            self.pay_to_bank(pi, th.assassinate);
        }
        self.enter_response(Pending {
            stage: Stage::Action,
            kind: PendingKind::Action { action, target, tax_role },
            actor: actor_id,
            claim,
            blockable,
            block_roles: roles,
            passes: Vec::new(),
            block: None,
            deflect: None,
            can_deflect: action == Action::Assassinate,
        });
        Ok(())
    }

    fn cmd_pass(&mut self, pi: usize) -> Result<(), CoupError> {
        let p = self.pending()?;
        let me = self.id_of(pi);
        if me == p.claimant() {
            return Err(CoupError::NotAllowed);
        }
        if p.passes.contains(&me) {
            return Ok(());
        }
        if let Phase::Response(pp) = &mut self.s.phase {
            pp.passes.push(me);
        }
        let p = self.pending()?;
        let responders = self.responders(&p);
        let all = !responders.is_empty() && responders.iter().all(|r| p.passes.contains(r));
        if all {
            self.resolve_unanimous(p);
        }
        Ok(())
    }

    fn cmd_challenge(&mut self, pi: usize) -> Result<(), CoupError> {
        let p = self.pending()?;
        if p.stage == Stage::Block {
            return Err(CoupError::WrongPhase);
        }
        let role = p.claim.ok_or(CoupError::NothingToChallenge)?;
        let challenger = self.id_of(pi);
        let claimant = p.claimant();
        if challenger == claimant {
            return Err(CoupError::NotAllowed);
        }
        let ci = self.idx(&claimant).ok_or(CoupError::UnknownPlayer)?;
        self.push(Event::Challenged {
            challenger: challenger.clone(),
            claimant: claimant.clone(),
            role,
        });

        if self.s.players[ci].holds(role) {
            // Claimant tells the truth: they swap the card, the challenger loses an influence,
            // then the claim proceeds.
            self.push(Event::ChallengeFailed {
                challenger: challenger.clone(),
                claimant: claimant.clone(),
                role,
            });
            self.prove_and_replace(ci, role);
            let next = if p.stage == Stage::Deflect {
                Next::AcceptDeflect { pending: Box::new(p.clone()), already_proven: true }
            } else {
                match p.kind.clone() {
                    PendingKind::EstateClaim { eliminated, coins, then } => Next::ApplyEstate {
                        claimant: p.actor.clone(),
                        eliminated,
                        coins,
                        then: Box::new(then),
                    },
                    PendingKind::ReactiveTax { original_actor, amount, then } => {
                        if p.blockable {
                            Next::ResumeBlock { pending: Box::new(p.clone()) }
                        } else {
                            Next::ApplyReactiveTax {
                                claimant: p.actor.clone(),
                                from: original_actor,
                                amount,
                                then: Box::new(then),
                            }
                        }
                    }
                    PendingKind::Action { action, target, tax_role } => {
                        if p.blockable {
                            Next::ResumeBlock { pending: Box::new(p.clone()) }
                        } else {
                            Next::ApplyAction { action, target, tax_role }
                        }
                    }
                }
            };
            self.request_loss(&challenger, LossReason::LostChallenge, next);
        } else {
            // Bluff caught. The whole action fails; costs are refunded as in the rulebook.
            self.push(Event::BluffCaught {
                challenger: challenger.clone(),
                claimant: claimant.clone(),
                role,
            });
            if p.stage == Stage::Deflect {
                self.gain_from_bank(ci, CONTESSA_DEFLECT_COST);
            } else {
                match &p.kind {
                    PendingKind::Action { action: Action::Assassinate, .. } => {
                        let cost = self.th().assassinate;
                        self.gain_from_bank(ci, cost);
                    }
                    PendingKind::Action { action: Action::SpeculatorGamble, .. } => {
                        // Failed Speculator bluff: ALL the claimant's coins go to the challenger.
                        let all = self.s.players[ci].coins;
                        self.transfer(ci, pi, all);
                    }
                    PendingKind::Action { action: Action::TaxAssignment, .. } => {
                        // Failed Customs Officer bluff: pay the challenger 1.
                        self.transfer(ci, pi, 1);
                    }
                    PendingKind::EstateClaim { coins, .. } => {
                        // Locked estate coins go back to the bank (the original let them vanish).
                        self.s.bank_coins += *coins;
                    }
                    _ => {}
                }
            }
            let next = if p.stage == Stage::Deflect {
                // The false deflection fails: the deflector takes the assassination themselves.
                Next::ApplyAction {
                    action: Action::Assassinate,
                    target: Some(claimant.clone()),
                    tax_role: None,
                }
            } else {
                match p.kind.clone() {
                    PendingKind::Action { .. } => Next::NextTurn,
                    PendingKind::ReactiveTax { then, .. } => then,
                    PendingKind::EstateClaim { then, .. } => then,
                }
            };
            self.request_loss(&claimant, LossReason::CaughtBluffing, next);
        }
        Ok(())
    }

    fn cmd_block(&mut self, pi: usize, role: Role) -> Result<(), CoupError> {
        let p = self.pending()?;
        let me = self.id_of(pi);
        if !p.may_block(&me) || !p.block_roles.contains(&role) {
            return Err(CoupError::NotAllowed);
        }
        let mut np = p.clone();
        np.stage = Stage::Block;
        np.block = Some(BlockInfo { blocker: me.clone(), role });
        np.passes.clear();
        self.push(Event::BlockDeclared { blocker: me, role });
        self.enter_response(np);
        Ok(())
    }

    fn cmd_challenge_block(&mut self, pi: usize) -> Result<(), CoupError> {
        let p = self.pending()?;
        if p.stage != Stage::Block {
            return Err(CoupError::WrongPhase);
        }
        let bi = p.block.clone().ok_or(CoupError::WrongPhase)?;
        let challenger = self.id_of(pi);
        if challenger == bi.blocker {
            return Err(CoupError::NotAllowed);
        }
        let bli = self.idx(&bi.blocker).ok_or(CoupError::UnknownPlayer)?;
        self.push(Event::Challenged {
            challenger: challenger.clone(),
            claimant: bi.blocker.clone(),
            role: bi.role,
        });
        if self.s.players[bli].holds(bi.role) {
            self.push(Event::ChallengeFailed {
                challenger: challenger.clone(),
                claimant: bi.blocker.clone(),
                role: bi.role,
            });
            self.prove_and_replace(bli, bi.role);
            self.request_loss(
                &challenger,
                LossReason::LostChallenge,
                Next::BlockStands { pending: Box::new(p.clone()) },
            );
        } else {
            self.push(Event::BluffCaught {
                challenger,
                claimant: bi.blocker.clone(),
                role: bi.role,
            });
            self.push(Event::BlockBroken { blocker: bi.blocker.clone(), role: bi.role });
            let next = match p.kind.clone() {
                PendingKind::Action { action, target, tax_role } => {
                    Next::ApplyAction { action, target, tax_role }
                }
                PendingKind::ReactiveTax { original_actor, amount, then } => {
                    Next::ApplyReactiveTax {
                        claimant: p.actor.clone(),
                        from: original_actor,
                        amount,
                        then: Box::new(then),
                    }
                }
                PendingKind::EstateClaim { .. } => Next::NextTurn,
            };
            self.request_loss(&bi.blocker, LossReason::CaughtBluffingBlock, next);
        }
        Ok(())
    }

    fn cmd_deflect(&mut self, pi: usize, new_target: PlayerId) -> Result<(), CoupError> {
        let p = self.pending()?;
        let me = self.id_of(pi);
        let is_my_assassination = matches!(
            &p.kind,
            PendingKind::Action { action: Action::Assassinate, target: Some(t), .. } if *t == me
        );
        if p.stage != Stage::Action || !p.can_deflect || !is_my_assassination {
            return Err(CoupError::NotAllowed);
        }
        if self.s.players[pi].coins < CONTESSA_DEFLECT_COST {
            return Err(CoupError::NotEnoughCoins { needed: CONTESSA_DEFLECT_COST });
        }
        let ni = self.idx(&new_target).ok_or(CoupError::InvalidTarget)?;
        if ni == pi || new_target == p.actor || !self.alive_i(ni) {
            return Err(CoupError::InvalidTarget);
        }
        self.pay_to_bank(pi, CONTESSA_DEFLECT_COST);
        let mut np = p.clone();
        np.stage = Stage::Deflect;
        np.deflect = Some(DeflectInfo { deflector: me.clone(), target: new_target.clone() });
        np.claim = Some(Role::Contessa);
        np.blockable = true;
        np.block_roles = vec![Role::Contessa];
        np.passes.clear();
        np.can_deflect = false;
        self.push(Event::DeflectDeclared { deflector: me, new_target });
        self.enter_response(np);
        Ok(())
    }

    fn cmd_choose_loss(&mut self, pi: usize, card_index: usize) -> Result<(), CoupError> {
        let loss = match &self.s.phase {
            Phase::Loss(l) => l.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        if self.s.players[pi].id != loss.player {
            return Err(CoupError::NotAllowed);
        }
        let ok = self.s.players[pi].hand.get(card_index).map(|c| !c.lost).unwrap_or(false);
        if !ok {
            return Err(CoupError::InvalidChoice);
        }
        self.mark_loss(pi, card_index);
        self.continue_after_loss(loss.next);
        Ok(())
    }

    fn cmd_choose_exchange(&mut self, pi: usize, indices: Vec<usize>) -> Result<(), CoupError> {
        let ex = match &self.s.phase {
            Phase::Exchange(x) => x.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        if self.s.players[pi].id != ex.player {
            return Err(CoupError::NotAllowed);
        }
        if indices.len() != ex.keep {
            return Err(CoupError::InvalidChoice);
        }
        for (k, &i) in indices.iter().enumerate() {
            if i >= ex.pool.len() || indices[..k].contains(&i) {
                return Err(CoupError::InvalidChoice);
            }
        }
        self.do_exchange(pi, &ex, &indices);
        Ok(())
    }

    fn do_exchange(&mut self, pi: usize, ex: &PendingExchange, indices: &[usize]) {
        let live = self.s.players[pi].live_slots();
        for (k, &pool_idx) in indices.iter().enumerate() {
            if let Some(&slot) = live.get(k) {
                self.s.players[pi].hand[slot].role = ex.pool[pool_idx].role;
            }
        }
        for (i, card) in ex.pool.iter().enumerate() {
            if !indices.contains(&i) {
                self.s.deck.push(card.role);
            }
        }
        rng::shuffle(self.rng, &mut self.s.deck);
        let player = self.id_of(pi);
        self.push(Event::CardsExchanged { player });
        self.next_turn();
    }

    fn cmd_estate(&mut self, pi: usize, claim: bool) -> Result<(), CoupError> {
        let e = match &self.s.phase {
            Phase::EstateClaim(e) => e.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        let me = self.id_of(pi);
        if me == e.eliminated {
            return Err(CoupError::NotAllowed);
        }
        if e.passed.contains(&me) {
            return Err(CoupError::AlreadyResponded);
        }
        if claim {
            self.enter_response(Pending {
                stage: Stage::Action,
                kind: PendingKind::EstateClaim {
                    eliminated: e.eliminated,
                    coins: e.coins,
                    then: e.then,
                },
                actor: me,
                claim: Some(Role::Lawyer),
                blockable: false,
                block_roles: Vec::new(),
                passes: Vec::new(),
                block: None,
                deflect: None,
                can_deflect: false,
            });
            return Ok(());
        }
        if let Phase::EstateClaim(ee) = &mut self.s.phase {
            ee.passed.push(me);
        }
        self.estate_check_all_passed();
        Ok(())
    }

    fn estate_check_all_passed(&mut self) {
        let e = match &self.s.phase {
            Phase::EstateClaim(e) => e.clone(),
            _ => return,
        };
        let eligible: Vec<PlayerId> =
            self.alive_ids().into_iter().filter(|id| *id != e.eliminated).collect();
        if eligible.iter().all(|id| e.passed.contains(id)) {
            self.s.bank_coins += e.coins;
            self.push(Event::EstateUnclaimed { eliminated: e.eliminated, coins: e.coins });
            self.run_next(e.then);
        }
    }

    fn cmd_reactive_tax(&mut self, pi: usize, claim: bool) -> Result<(), CoupError> {
        let rt = match &self.s.phase {
            Phase::ReactiveTax(r) => r.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        let me = self.id_of(pi);
        if me == rt.actor {
            return Err(CoupError::NotAllowed);
        }
        if rt.responded.contains(&me) {
            return Err(CoupError::AlreadyResponded);
        }
        let eligible: Vec<PlayerId> =
            self.alive_ids().into_iter().filter(|id| *id != rt.actor).collect();
        if let Phase::ReactiveTax(r) = &mut self.s.phase {
            if claim && r.claimed_by.is_none() {
                // First claim wins and closes the window for everyone.
                r.claimed_by = Some(me.clone());
                for id in &eligible {
                    if !r.responded.contains(id) {
                        r.responded.push(id.clone());
                    }
                }
            } else {
                r.responded.push(me);
            }
        }
        self.reactive_tax_check_done(&eligible);
        Ok(())
    }

    fn reactive_tax_check_done(&mut self, eligible: &[PlayerId]) {
        let rt = match &self.s.phase {
            Phase::ReactiveTax(r) => r.clone(),
            _ => return,
        };
        if eligible.iter().all(|id| rt.responded.contains(id)) {
            self.finish_reactive_tax(rt);
        }
    }

    fn cmd_inspect(&mut self, pi: usize, force_swap: bool) -> Result<(), CoupError> {
        let insp = match &self.s.phase {
            Phase::Inspect(i) => i.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        if self.s.players[pi].id != insp.actor {
            return Err(CoupError::NotAllowed);
        }
        self.do_inspect(&insp, force_swap);
        Ok(())
    }

    fn do_inspect(&mut self, insp: &PendingInspect, force_swap: bool) {
        let mut swapped = false;
        if force_swap {
            if let Some(ti) = self.idx(&insp.target) {
                let live = self
                    .s
                    .players[ti]
                    .hand
                    .get(insp.target_hand_index)
                    .map(|c| !c.lost)
                    .unwrap_or(false);
                if live {
                    let old = self.s.players[ti].hand[insp.target_hand_index].role;
                    self.s.deck.push(old);
                    rng::shuffle(self.rng, &mut self.s.deck);
                    let new_role = self.s.deck.pop().unwrap_or(old);
                    self.s.players[ti].hand[insp.target_hand_index].role = new_role;
                    swapped = true;
                }
            }
        }
        self.push(Event::InspectResolved {
            actor: insp.actor.clone(),
            target: insp.target.clone(),
            swapped,
        });
        self.next_turn();
    }

    fn cmd_jester(&mut self, pi: usize, keep_temp: usize, replace: usize) -> Result<(), CoupError> {
        let j = match &self.s.phase {
            Phase::JesterSwap(j) => j.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        if self.s.players[pi].id != j.actor {
            return Err(CoupError::NotAllowed);
        }
        if keep_temp > 1 {
            return Err(CoupError::InvalidChoice);
        }
        let ok = self.s.players[pi].hand.get(replace).map(|c| !c.lost).unwrap_or(false);
        if !ok {
            return Err(CoupError::InvalidChoice);
        }
        let ti = self.idx(&j.target).ok_or(CoupError::UnknownPlayer)?;
        let slot = match &j.temps[1].source {
            TempSource::Target { hand_index } => *hand_index,
            TempSource::Deck => return Err(CoupError::InvalidChoice),
        };
        let kept = j.temps[keep_temp].role;
        let other = j.temps[1 - keep_temp].clone();
        let old = self.s.players[pi].hand[replace].role;
        self.s.players[pi].hand[replace].role = kept;
        match other.source {
            TempSource::Target { .. } => {
                // Actor kept the deck card: target keeps its own card, actor's old card goes to the deck.
                self.s.players[ti].hand[slot].role = other.role;
                self.s.deck.push(old);
            }
            TempSource::Deck => {
                // Actor kept the target's card: target gets the actor's old card, deck card returns.
                self.s.deck.push(other.role);
                self.s.players[ti].hand[slot].role = old;
            }
        }
        rng::shuffle(self.rng, &mut self.s.deck);
        self.push(Event::JesterResolved { actor: j.actor.clone(), target: j.target.clone() });
        self.next_turn();
        Ok(())
    }

    // ── Socialist ────────────────────────────────────────────

    fn cmd_socialist_give(&mut self, pi: usize, give: SocialistGive) -> Result<(), CoupError> {
        let s = match &self.s.phase {
            Phase::SocialistShare(s) => s.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        if s.stage != SocialistStage::Opponents {
            return Err(CoupError::WrongPhase);
        }
        let me = self.id_of(pi);
        if !s.opponents.contains(&me) {
            return Err(CoupError::NotAllowed);
        }
        if s.choices.iter().any(|c| c.player == me) {
            return Err(CoupError::AlreadyResponded);
        }
        match &give {
            SocialistGive::Coin => {
                if self.s.players[pi].coins == 0 {
                    return Err(CoupError::InvalidChoice);
                }
            }
            SocialistGive::Card { hand_index } => {
                if !self.s.players[pi].live_slots().contains(hand_index) {
                    return Err(CoupError::InvalidChoice);
                }
            }
        }
        if let Phase::SocialistShare(ss) = &mut self.s.phase {
            ss.choices.push(SocialistPick { player: me, give });
        }
        self.socialist_check_all_chosen();
        Ok(())
    }

    fn socialist_check_all_chosen(&mut self) {
        let s = match &self.s.phase {
            Phase::SocialistShare(s) => s.clone(),
            _ => return,
        };
        let all = s.opponents.iter().all(|o| s.choices.iter().any(|c| c.player == *o));
        if !all {
            return;
        }
        let ai = match self.idx(&s.actor) {
            Some(i) => i,
            None => {
                self.next_turn();
                return;
            }
        };
        let mut pool: Vec<PoolEntry> = Vec::new();
        let mut has_cards = false;
        for c in &s.choices {
            if let SocialistGive::Card { hand_index } = &c.give {
                has_cards = true;
                if let Some(oi) = self.idx(&c.player) {
                    let role = self.s.players[oi].hand[*hand_index].role;
                    pool.push(PoolEntry {
                        id: 0,
                        role,
                        origin: PoolOrigin::Opponent {
                            player: c.player.clone(),
                            hand_index: *hand_index,
                        },
                    });
                }
            }
        }
        if !has_cards {
            // Coins only: nothing for the actor to choose.
            self.socialist_finish(&s, &[]);
            return;
        }
        let live = self.s.players[ai].live_slots();
        for &k in &live {
            let role = self.s.players[ai].hand[k].role;
            pool.push(PoolEntry { id: 0, role, origin: PoolOrigin::Own { hand_index: k } });
        }
        rng::shuffle(self.rng, &mut pool);
        for (i, e) in pool.iter_mut().enumerate() {
            e.id = i as u8;
        }
        let must_keep = live.len().min(2);
        let mut ns = s.clone();
        ns.stage = SocialistStage::Actor;
        ns.pool = pool;
        ns.must_keep = must_keep;
        self.enter_decision(Phase::SocialistShare(ns));
    }

    fn cmd_socialist_keep(&mut self, pi: usize, ids: Vec<u8>) -> Result<(), CoupError> {
        let s = match &self.s.phase {
            Phase::SocialistShare(s) => s.clone(),
            _ => return Err(CoupError::WrongPhase),
        };
        if s.stage != SocialistStage::Actor {
            return Err(CoupError::WrongPhase);
        }
        if self.s.players[pi].id != s.actor {
            return Err(CoupError::NotAllowed);
        }
        if ids.len() != s.must_keep {
            return Err(CoupError::InvalidChoice);
        }
        for (k, id) in ids.iter().enumerate() {
            if !s.pool.iter().any(|e| e.id == *id) || ids[..k].contains(id) {
                return Err(CoupError::InvalidChoice);
            }
        }
        self.socialist_finish(&s, &ids);
        Ok(())
    }

    /// Resolve the Socialist action. `keep` = pool ids the actor keeps (empty if only coins).
    fn socialist_finish(&mut self, s: &PendingSocialist, keep: &[u8]) {
        let ai = match self.idx(&s.actor) {
            Some(i) => i,
            None => {
                self.next_turn();
                return;
            }
        };
        let mut coins_collected = 0u32;
        for c in &s.choices {
            if let SocialistGive::Coin = c.give {
                if let Some(oi) = self.idx(&c.player) {
                    coins_collected += self.transfer(oi, ai, 1);
                }
            }
        }
        let mut cards = 0u32;
        if !s.pool.is_empty() {
            let live = self.s.players[ai].live_slots();
            let kept: Vec<&PoolEntry> = s.pool.iter().filter(|e| keep.contains(&e.id)).collect();
            let unkept: Vec<&PoolEntry> = s.pool.iter().filter(|e| !keep.contains(&e.id)).collect();
            // Actor ends with exactly the kept cards, in their live slots.
            for (k, e) in kept.iter().enumerate() {
                if let Some(&slot) = live.get(k) {
                    self.s.players[ai].hand[slot].role = e.role;
                }
            }
            // Un-kept cards are dealt back, in random order, into the slots taken from opponents.
            let mut back: Vec<Role> = unkept.iter().map(|e| e.role).collect();
            rng::shuffle(self.rng, &mut back);
            let mut slots: Vec<(usize, usize)> = Vec::new();
            for e in &s.pool {
                if let PoolOrigin::Opponent { player, hand_index } = &e.origin {
                    if let Some(oi) = self.idx(player) {
                        slots.push((oi, *hand_index));
                    }
                }
            }
            cards = slots.len() as u32;
            for (j, (oi, hi)) in slots.iter().enumerate() {
                if let Some(&r) = back.get(j) {
                    self.s.players[*oi].hand[*hi].role = r;
                }
            }
            for r in back.iter().skip(slots.len()) {
                self.s.deck.push(*r);
            }
        }
        self.push(Event::SocialistResolved {
            actor: s.actor.clone(),
            coins: coins_collected,
            cards,
        });
        self.next_turn();
    }

    // ─────────────────────────────────────────────────────────
    // Timeouts: every window has a safe default
    // ─────────────────────────────────────────────────────────

    pub(crate) fn timeout(&mut self) {
        match self.s.phase.clone() {
            Phase::AwaitingAction => {
                // Original: auto Income (+1) even when a Coup was mandatory.
                let a = self.s.turn_index;
                if self.alive_i(a) {
                    let player = self.id_of(a);
                    self.push(Event::TimedOut { player: Some(player) });
                    self.gain_from_bank(a, 1);
                }
                self.next_turn();
            }
            Phase::Response(p) => {
                self.push(Event::TimedOut { player: None });
                self.resolve_unanimous(p);
            }
            Phase::Loss(l) => {
                if let Some(i) = self.idx(&l.player) {
                    self.push(Event::TimedOut { player: Some(l.player.clone()) });
                    let live = self.s.players[i].live_slots();
                    if let Some(&slot) = rng::pick(self.rng, &live) {
                        self.mark_loss(i, slot);
                        self.continue_after_loss(l.next);
                        return;
                    }
                }
                self.run_next(l.next);
            }
            Phase::Exchange(x) => {
                self.push(Event::TimedOut { player: Some(x.player.clone()) });
                if let Some(pi) = self.idx(&x.player) {
                    // Keep the current hand (pool entries 0..keep are the hand cards).
                    let indices: Vec<usize> = (0..x.keep).collect();
                    self.do_exchange(pi, &x, &indices);
                } else {
                    self.next_turn();
                }
            }
            Phase::EstateClaim(e) => {
                self.push(Event::TimedOut { player: None });
                self.s.bank_coins += e.coins;
                self.push(Event::EstateUnclaimed { eliminated: e.eliminated, coins: e.coins });
                self.run_next(e.then);
            }
            Phase::ReactiveTax(rt) => {
                self.push(Event::TimedOut { player: None });
                self.finish_reactive_tax(rt);
            }
            Phase::Inspect(i) => {
                self.push(Event::TimedOut { player: Some(i.actor.clone()) });
                self.do_inspect(&i, false);
            }
            Phase::JesterSwap(j) => {
                // Fizzle: deck card goes back, nothing changes.
                self.push(Event::TimedOut { player: Some(j.actor.clone()) });
                if let Some(t) = j.temps.first() {
                    self.s.deck.push(t.role);
                    rng::shuffle(self.rng, &mut self.s.deck);
                }
                self.next_turn();
            }
            Phase::SocialistShare(s) => {
                self.push(Event::TimedOut { player: None });
                match s.stage {
                    SocialistStage::Opponents => {
                        // Players who didn't choose give a coin if they have one, else a random card.
                        for o in s.opponents.clone() {
                            if s.choices.iter().any(|c| c.player == o) {
                                continue;
                            }
                            let oi = match self.idx(&o) {
                                Some(i) => i,
                                None => continue,
                            };
                            let give = if self.s.players[oi].coins > 0 {
                                SocialistGive::Coin
                            } else {
                                let live = self.s.players[oi].live_slots();
                                match rng::pick(self.rng, &live).copied() {
                                    Some(h) => SocialistGive::Card { hand_index: h },
                                    None => continue,
                                }
                            };
                            if let Phase::SocialistShare(ss) = &mut self.s.phase {
                                ss.choices.push(SocialistPick { player: o, give });
                            }
                        }
                        self.socialist_check_all_chosen();
                    }
                    SocialistStage::Actor => {
                        // Keep the actor's own cards.
                        let keep: Vec<u8> = s
                            .pool
                            .iter()
                            .filter(|e| matches!(e.origin, PoolOrigin::Own { .. }))
                            .map(|e| e.id)
                            .take(s.must_keep)
                            .collect();
                        self.socialist_finish(&s, &keep);
                    }
                }
            }
            Phase::GameOver { .. } => {}
        }
    }
}
