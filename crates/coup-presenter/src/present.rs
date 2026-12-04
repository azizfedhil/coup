//! Presenter state, snapshot → `TableVm` conversion, and `UiAction` → `Command` mapping.

use coup_core::{
    view::PendingKindView, Action, Command, DisabledReason, GameView, PhaseView, PlayerView, Stage,
};
use coup_net::{ClientState, Conn, NumberedEvent, RejectCode};

use crate::{
    common::{hue_of, is_waiting_on, me_view, others_in_order, player_name, HUE_COUNT},
    content,
    events::{self, action_title},
    input::{Nav, PendingChoice, SelectionState, UiAction},
    prompts::{self, Act},
    strings as s,
    vm::{
        ActionGlyphVm, ActionState, ActionVm, CardVm, CountdownVm, HandCardVm, PillVm, SeatVm,
        TableVm, TurnVm,
    },
};

/// Toast lifetime in milliseconds.
const TOAST_MS: u64 = 2_500;

/// Presenter-owned selection, event strip, toast and timer baseline.
pub struct Presenter {
    sel: SelectionState,
    event_line: String,
    toast: Option<(String, u64)>,
    /// (phase id, first remaining time seen for that phase).
    phase_timer: Option<(u64, u64)>,
}

impl Default for Presenter {
    fn default() -> Self {
        Self::new()
    }
}

impl Presenter {
    /// Creates a presenter with nothing selected.
    pub fn new() -> Self {
        Presenter {
            sel: SelectionState::default(),
            event_line: String::new(),
            toast: None,
            phase_timer: None,
        }
    }

    /// Builds the table view-model; `None` unless the client is in a running game.
    pub fn present(&mut self, state: &ClientState, now_ms: u64) -> Option<TableVm> {
        if state.conn != Conn::InGame {
            return None;
        }
        let view = &state.snapshot.as_ref()?.view;
        let me = view.you.as_deref()?;
        self.sel.synchronize(view.phase_id, &view.turn_player);

        let me_player = me_view(view, me);
        let i_am_out = me_player.map_or(true, |player| !player.alive);
        let game_over = matches!(view.phase, PhaseView::GameOver { .. });

        let hand: Vec<HandCardVm> = match me_player {
            Some(player) => player
                .hand
                .iter()
                .enumerate()
                .map(|(index, card)| HandCardVm {
                    role: card.role.map(|role| role.id().to_owned()),
                    lost: card.lost,
                    index,
                })
                .collect(),
            None => Vec::new(),
        };

        let remaining = state.remaining_ms(now_ms);
        let fraction = self.fraction(view.phase_id, remaining);
        let timer_text = remaining.map_or_else(String::new, format_timer);

        let turn = TurnVm {
            turn_label: s::TURN_OF.to_owned(),
            name: player_name(view, &view.turn_player),
            hue: hue_of(view, &view.turn_player),
            timer_label: if matches!(view.phase, PhaseView::AwaitingAction) {
                s::TURN_TIMER.to_owned()
            } else {
                s::DECISION_TIMER.to_owned()
            },
            timer_text: timer_text.clone(),
            countdown_fraction: fraction.unwrap_or(0.0),
        };

        let prompt = prompts::build(&self.sel, view).map(|built| {
            let mut vm = built.vm;
            vm.countdown = fraction.map(|fraction| CountdownVm {
                label: s::DECISION_TIMER.to_owned(),
                text: timer_text.clone(),
                fraction,
            });
            vm
        });

        let banner = if game_over {
            None
        } else if i_am_out {
            Some(s::ELIMINATED.to_owned())
        } else if prompt.is_some() {
            None
        } else {
            waiting_banner(view, me)
        };
        let banner_timer = if banner.is_some() && !i_am_out && !timer_text.is_empty() {
            Some(timer_text.clone())
        } else {
            None
        };

        let toast = match &self.toast {
            Some((line, expires)) if now_ms < *expires => Some(line.clone()),
            _ => None,
        };
        if toast.is_none() {
            self.toast = None;
        }

        let event = if self.event_line.is_empty() {
            s::fill(s::TURN_EVENT, &[("name", turn.name.clone())])
        } else {
            self.event_line.clone()
        };

        Some(TableVm {
            hand,
            my_coins: me_player.map_or(0, |player| player.coins),
            i_am_out,
            turn,
            deck: view.deck_count,
            bank: view.bank_coins,
            pills: make_pills(view),
            seats: others_in_order(view, me)
                .into_iter()
                .map(|(index, player)| make_seat(view, player, index))
                .collect(),
            event,
            banner,
            banner_timer,
            actions: make_actions(view, me_player),
            prompt,
            toast,
        })
    }

    /// Maps a screen action to a command. `Some` means "send it to the host".
    pub fn ui(&mut self, action: UiAction, state: &ClientState) -> Option<Command> {
        if state.conn != Conn::InGame {
            return None;
        }
        let view = &state.snapshot.as_ref()?.view;
        let me = view.you.as_deref()?;
        self.sel.synchronize(view.phase_id, &view.turn_player);
        if !crate::common::is_alive(view, me) {
            return None;
        }

        match action {
            UiAction::ChooseAction(action) => self.choose_action(view, me, action),
            UiAction::PickPlayer(id) => {
                let allowed = self.pickable_targets(view, me);
                if allowed.iter().any(|candidate| *candidate == id) {
                    self.sel.target = Some(id);
                }
                None
            }
            UiAction::PickRole(role) => {
                if matches!(self.sel.pending, Some(PendingChoice::TaxRole))
                    && view.roles_in_play.contains(&role)
                {
                    self.sel.role = Some(role);
                }
                None
            }
            UiAction::ToggleCard(index) => self.toggle(view, me, index),
            UiAction::Button(index) => {
                let built = prompts::build(&self.sel, view)?;
                let act = built.acts.get(index)?.clone();
                match act {
                    Act::Send(command) => Some(command),
                    Act::Confirm => self.confirm(view, me),
                    Act::Cancel => {
                        self.sel.clear();
                        None
                    }
                    Act::Back => {
                        self.go_back();
                        None
                    }
                    Act::OpenDeflect => {
                        self.sel.clear();
                        self.sel.pending = Some(PendingChoice::Deflect);
                        None
                    }
                    Act::Nav(_) => None,
                }
            }
            UiAction::Confirm => self.confirm(view, me),
            UiAction::Cancel => {
                if matches!(view.phase, PhaseView::JesterSwap { .. }) && self.sel.step > 0 {
                    self.go_back();
                } else {
                    self.sel.clear();
                }
                None
            }
        }
    }

    /// Returns where the app should navigate when a Game Over button is pressed.
    pub fn nav(&self, action: &UiAction, state: &ClientState) -> Option<Nav> {
        let UiAction::Button(index) = action else {
            return None;
        };
        let view = &state.snapshot.as_ref()?.view;
        let built = prompts::build(&self.sel, view)?;
        match built.acts.get(*index)? {
            Act::Nav(nav) => Some(*nav),
            _ => None,
        }
    }

    /// Updates the event strip from newly observed public events.
    ///
    /// Within one batch the generic "whose turn" line never replaces a more informative one.
    pub fn feed_events(&mut self, batch: Vec<NumberedEvent>, view: &GameView) {
        let mut best: Option<String> = None;
        let mut marker: Option<String> = None;
        for numbered in &batch {
            let Some(line) = events::event_line(&numbered.event, view) else {
                continue;
            };
            if events::is_turn_marker(&numbered.event) {
                marker = Some(line);
            } else {
                best = Some(line);
            }
        }
        if let Some(line) = best.or(marker) {
            self.event_line = line;
        }
    }

    /// Shows a short toast for a rejected command.
    pub fn show_reject(&mut self, code: RejectCode, now_ms: u64) {
        match code {
            RejectCode::NotYourTurn
            | RejectCode::NotAllowed
            | RejectCode::Invalid
            | RejectCode::NoReply => {
                self.toast = Some((
                    s::ACTION_NOT_ALLOWED.to_owned(),
                    now_ms.saturating_add(TOAST_MS),
                ));
            }
            RejectCode::Stale | RejectCode::GameOver | RejectCode::NoGame => {}
        }
    }

    // ── internals ──────────────────────────────────────────────────────────

    /// Remaining share of the phase time, using the first remaining time seen per phase.
    fn fraction(&mut self, phase_id: u64, remaining: Option<u64>) -> Option<f32> {
        let remaining = remaining?;
        let total = match self.phase_timer {
            Some((id, total)) if id == phase_id => total,
            _ => {
                self.phase_timer = Some((phase_id, remaining));
                remaining
            }
        };
        if total == 0 {
            Some(0.0)
        } else {
            Some((remaining as f32 / total as f32).clamp(0.0, 1.0))
        }
    }

    fn choose_action(&mut self, view: &GameView, me: &str, action: Action) -> Option<Command> {
        if !matches!(view.phase, PhaseView::AwaitingAction) || view.turn_player.as_str() != me {
            return None;
        }
        let info = view
            .actions
            .iter()
            .find(|info| info.action == action && info.enabled)?;
        self.sel.clear();
        if action == Action::TaxAssignment {
            self.sel.pending = Some(PendingChoice::TaxRole);
            None
        } else if info.needs_target {
            self.sel.pending = Some(PendingChoice::Target(action));
            None
        } else {
            Some(Command::TakeAction { action, target: None, tax_role: None })
        }
    }

    /// Player ids that the open target sheet accepts.
    fn pickable_targets(&self, view: &GameView, me: &str) -> Vec<String> {
        let exclude: Option<String> = match (&self.sel.pending, &view.phase) {
            (Some(PendingChoice::Target(_)), PhaseView::AwaitingAction) => None,
            (Some(PendingChoice::Deflect), PhaseView::Response { actor, .. }) => {
                Some(actor.clone())
            }
            _ => return Vec::new(),
        };
        prompts::target_candidates(view, me, exclude.as_deref())
            .into_iter()
            .map(|(_, player)| player.id.clone())
            .collect()
    }

    fn go_back(&mut self) {
        self.sel.step = 0;
        self.sel.picked.clear();
        if let Some(temp) = self.sel.temp {
            self.sel.picked.push(temp);
        }
    }

    /// Handles a tap on the n-th selectable card of the open sheet.
    fn toggle(&mut self, view: &GameView, me: &str, index: usize) -> Option<Command> {
        match &view.phase {
            PhaseView::Loss { player, .. } if player.as_str() == me => {
                let live = prompts::live_hand(view, me);
                if live.iter().any(|(slot, _)| *slot == index) {
                    self.sel.pick_one(index);
                }
                None
            }
            PhaseView::Exchange { player, keep, pool: Some(pool), .. }
                if player.as_str() == me =>
            {
                if index < pool.len() {
                    self.sel.toggle_limited(index, *keep);
                }
                None
            }
            PhaseView::JesterSwap { actor, temps: Some(temps), .. } if actor.as_str() == me => {
                if self.sel.step == 0 {
                    if index < temps.len() {
                        self.sel.pick_one(index);
                        self.sel.temp = Some(index);
                    }
                } else if prompts::live_hand(view, me).iter().any(|(slot, _)| *slot == index) {
                    self.sel.pick_one(index);
                }
                None
            }
            PhaseView::SocialistShare {
                stage: coup_core::SocialistStage::Opponents,
                my_options: Some(options),
                ..
            } => {
                // Giving a card is a single tap: the card is the whole decision.
                options.cards.get(index).map(|(hand_index, _)| Command::SocialistGive {
                    give: coup_core::SocialistGive::Card { hand_index: *hand_index },
                })
            }
            PhaseView::SocialistShare {
                actor,
                stage: coup_core::SocialistStage::Actor,
                pool: Some(pool),
                must_keep,
                ..
            } if actor.as_str() == me => {
                if index < pool.len() {
                    self.sel.toggle_limited(index, *must_keep);
                }
                None
            }
            _ => None,
        }
    }

    /// Validates the current selection and produces the command, or advances a step.
    fn confirm(&mut self, view: &GameView, me: &str) -> Option<Command> {
        match &view.phase {
            PhaseView::AwaitingAction if view.turn_player.as_str() == me => {
                match self.sel.pending.clone()? {
                    PendingChoice::Target(action) => {
                        let target = self.sel.target.clone()?;
                        if !self.pickable_targets(view, me).contains(&target) {
                            return None;
                        }
                        Some(Command::TakeAction {
                            action,
                            target: Some(target),
                            tax_role: None,
                        })
                    }
                    PendingChoice::TaxRole => {
                        let role = self.sel.role?;
                        if !view.roles_in_play.contains(&role) {
                            return None;
                        }
                        Some(Command::TakeAction {
                            action: Action::TaxAssignment,
                            target: None,
                            tax_role: Some(role),
                        })
                    }
                    PendingChoice::Deflect => None,
                }
            }
            PhaseView::Response { .. } if is_waiting_on(view, me) => {
                if !matches!(self.sel.pending, Some(PendingChoice::Deflect)) {
                    return None;
                }
                let target = self.sel.target.clone()?;
                if !self.pickable_targets(view, me).contains(&target) {
                    return None;
                }
                Some(Command::Deflect { target })
            }
            PhaseView::Loss { player, .. } if player.as_str() == me => {
                let card_index = prompts::effective_loss_pick(&self.sel, view, me)?;
                Some(Command::ChooseLoss { card_index })
            }
            PhaseView::Exchange { player, keep, pool: Some(pool), .. }
                if player.as_str() == me =>
            {
                if self.sel.picked.len() != *keep
                    || self.sel.picked.iter().any(|index| *index >= pool.len())
                {
                    return None;
                }
                Some(Command::ChooseExchange { pool_indices: self.sel.picked.clone() })
            }
            PhaseView::JesterSwap { actor, temps: Some(temps), .. } if actor.as_str() == me => {
                let picked = *self.sel.picked.first()?;
                if self.sel.step == 0 {
                    if picked >= temps.len() {
                        return None;
                    }
                    self.sel.temp = Some(picked);
                    self.sel.step = 1;
                    self.sel.picked.clear();
                    None
                } else {
                    if !prompts::live_hand(view, me).iter().any(|(slot, _)| *slot == picked) {
                        return None;
                    }
                    Some(Command::JesterSwap {
                        keep_temp: self.sel.temp.unwrap_or(0),
                        replace_hand_index: picked,
                    })
                }
            }
            PhaseView::SocialistShare {
                actor,
                stage: coup_core::SocialistStage::Actor,
                pool: Some(pool),
                must_keep,
                ..
            } if actor.as_str() == me => {
                if self.sel.picked.len() != *must_keep
                    || self.sel.picked.iter().any(|index| *index >= pool.len())
                {
                    return None;
                }
                let pool_ids: Vec<u8> = self
                    .sel
                    .picked
                    .iter()
                    .filter_map(|index| pool.get(*index).map(|entry| entry.id))
                    .collect();
                Some(Command::SocialistKeep { pool_ids })
            }
            _ => None,
        }
    }
}

// ── view-model helpers ──────────────────────────────────────────────────────

fn format_timer(remaining_ms: u64) -> String {
    let seconds = remaining_ms.saturating_add(999) / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// "نستناو X" built from `waiting_on`, excluding the viewer; more than two names are shortened.
fn waiting_banner(view: &GameView, me: &str) -> Option<String> {
    let names: Vec<String> = view
        .waiting_on
        .iter()
        .filter(|id| id.as_str() != me)
        .map(|id| player_name(view, id))
        .collect();
    if names.is_empty() {
        return None;
    }
    let mut joined = names
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<String>>()
        .join("، ");
    if names.len() > 2 {
        joined.push(' ');
        joined.push_str(&s::fill(s::AND_MORE, &[("n", (names.len() - 2).to_string())]));
    }
    Some(s::fill(s::WAITING_FOR, &[("names", joined)]))
}

fn make_pills(view: &GameView) -> Vec<PillVm> {
    let mut pills = Vec::new();
    if let PhaseView::Response { stage, claim, actor, block, deflect, .. } = &view.phase {
        let label = match *stage {
            Stage::Action => claim.map(|role| {
                s::fill(
                    s::CLAIM_EVENT,
                    &[
                        ("name", player_name(view, actor)),
                        ("role", content::role_name(role)),
                    ],
                )
            }),
            Stage::Block => block.as_ref().map(|info| {
                s::fill(
                    s::BLOCK_EVENT,
                    &[
                        ("role", content::role_name(info.role)),
                        ("name", player_name(view, &info.blocker)),
                    ],
                )
            }),
            Stage::Deflect => deflect.as_ref().map(|info| {
                s::fill(
                    s::DEFLECT_PILL,
                    &[("deflector", player_name(view, &info.deflector))],
                )
            }),
        };
        if let Some(label) = label {
            pills.push(PillVm { label, primary: true });
        }
    }
    let alive = view.players.iter().filter(|player| player.alive).count();
    pills.push(PillVm {
        label: s::fill(s::PLAYERS_LEFT, &[("n", alive.to_string())]),
        primary: false,
    });
    pills.push(PillVm {
        label: s::fill(s::FORCED_COUP, &[("n", view.thresholds.must_coup.to_string())]),
        primary: false,
    });
    pills
}

/// Status line of the current claimant (actor, blocker or deflector), if `id` is that player.
fn claimant_status(view: &GameView, id: &str) -> Option<String> {
    let PhaseView::Response { stage, kind, actor, claim, block, deflect, .. } = &view.phase
    else {
        return None;
    };
    match *stage {
        Stage::Action => {
            if actor.as_str() != id {
                return None;
            }
            let action = match kind {
                PendingKindView::Action { action, .. } => Some(*action),
                _ => None,
            };
            match (claim, action) {
                (Some(role), Some(action)) => Some(s::fill(
                    s::CLAIM_STATUS,
                    &[
                        ("action", action_title(action, view)),
                        ("role", content::role_name(*role)),
                    ],
                )),
                (Some(role), None) => Some(s::fill(
                    s::CLAIM_ROLE,
                    &[("role", content::role_name(*role))],
                )),
                (None, Some(action)) => Some(action_title(action, view)),
                (None, None) => None,
            }
        }
        Stage::Block => match block {
            Some(info) if info.blocker.as_str() == id => Some(s::fill(
                s::BLOCK_STATUS,
                &[("role", content::role_name(info.role))],
            )),
            _ => None,
        },
        Stage::Deflect => match deflect {
            Some(info) if info.deflector.as_str() == id => Some(s::DEFLECT_STATUS.to_owned()),
            _ => None,
        },
    }
}

fn make_seat(view: &GameView, player: &PlayerView, index: usize) -> SeatVm {
    let live_cards = player.hand.iter().filter(|card| !card.lost).count();
    let status = if !player.alive {
        s::ELIMINATED.to_owned()
    } else if let Some(line) = claimant_status(view, &player.id) {
        line
    } else if player.is_bot && is_waiting_on(view, &player.id) {
        s::THINKING.to_owned()
    } else if live_cards == 1 {
        s::ONE_CARD_LEFT.to_owned()
    } else {
        s::WAITING.to_owned()
    };
    SeatVm {
        id: player.id.clone(),
        name: player.name.clone(),
        status,
        hue: index % HUE_COUNT,
        coins: player.coins,
        active: player.id == view.turn_player,
        out: !player.alive,
        cards: player
            .hand
            .iter()
            .map(|card| CardVm {
                // A live opponent card is hidden by the host; a lost card shows its real face.
                role: if card.lost {
                    card.role.map(|role| role.id().to_owned())
                } else {
                    None
                },
                lost: card.lost,
            })
            .collect(),
    }
}

fn action_order(action: Action) -> u8 {
    match action {
        Action::Tax => 0,
        Action::ForeignAid => 1,
        Action::Income => 2,
        Action::Steal => 3,
        Action::Assassinate => 4,
        Action::Exchange => 5,
        Action::Coup => 6,
        Action::BureaucratTax => 7,
        Action::SpeculatorGamble => 8,
        Action::InquireExchange => 9,
        Action::InquireInspect => 10,
        Action::JesterDisorder => 11,
        Action::SocialistShare => 12,
        Action::Invoice => 13,
        Action::TaxAssignment => 14,
    }
}

fn disabled_tag(reason: Option<DisabledReason>) -> String {
    match reason {
        Some(DisabledReason::MustCoup) => s::REASON_MUST_COUP.to_owned(),
        Some(DisabledReason::NotEnoughCoins) => s::REASON_NOT_ENOUGH.to_owned(),
        Some(DisabledReason::NoTargets) => s::REASON_NO_TARGETS.to_owned(),
        Some(DisabledReason::CannotAffordTax) => s::REASON_TAX.to_owned(),
        Some(DisabledReason::NotYourTurn) | None => String::new(),
    }
}

fn make_actions(view: &GameView, me: Option<&PlayerView>) -> Vec<ActionVm> {
    let mut infos: Vec<&coup_core::ActionInfo> = view.actions.iter().collect();
    infos.sort_by_key(|info| action_order(info.action));
    infos
        .into_iter()
        .map(|info| {
            let holds_claim = match (info.claim, me) {
                (Some(claim), Some(player)) => player
                    .hand
                    .iter()
                    .any(|card| !card.lost && card.role == Some(claim)),
                _ => false,
            };
            let state = if !info.enabled {
                ActionState::Disabled
            } else if info.claim.is_some() && holds_claim {
                ActionState::Primary
            } else {
                ActionState::Normal
            };
            let tag = if !info.enabled {
                disabled_tag(info.reason)
            } else if let Some(claim) = info.claim {
                s::fill(s::CLAIM_ROLE, &[("role", content::role_name(claim))])
            } else {
                String::new()
            };
            let glyph = match info.action {
                Action::Income => ActionGlyphVm::Text(s::PLUS_ONE.to_owned()),
                Action::ForeignAid => ActionGlyphVm::Text(s::PLUS_TWO.to_owned()),
                Action::Coup => ActionGlyphVm::Text(format!("-{}", view.thresholds.coup)),
                _ => match info.claim {
                    Some(role) => ActionGlyphVm::Role(role.id().to_owned()),
                    None => ActionGlyphVm::Text(String::new()),
                },
            };
            ActionVm {
                action: info.action,
                glyph,
                label: action_title(info.action, view),
                tag,
                state,
                wide: info.action == Action::Coup,
            }
        })
        .collect()
}
