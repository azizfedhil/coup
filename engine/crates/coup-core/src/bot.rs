//! Bot brain, ported from the `_onlineCoupAI*` functions.
//!
//! It is a *pure decision function*: given the full state and a bot id, return the
//! command that bot would send right now (or `None` if it has nothing to do).
//! The server owns the pacing: the original waited 1.5-4 s with random jitter before
//! each AI move (see [`suggested_delay_ms`]) so bots feel human.
//!
//! The heuristics are deliberately simple (random with weights), exactly like the
//! original - there is no hand tracking or bluff modelling.

use crate::rng::{self, Rng};
use crate::rules::*;
use crate::types::*;

/// Weighted action table from `_onlineCoupAIAction`.
fn action_weight(a: Action) -> usize {
    match a {
        Action::Income => 10,
        Action::ForeignAid => 15,
        Action::Tax => 25,
        Action::BureaucratTax => 20,
        Action::SpeculatorGamble => 20,
        Action::Steal => 20,
        Action::Invoice => 20,
        Action::TaxAssignment => 15,
        Action::Assassinate => 15,
        Action::Exchange => 5,
        Action::InquireExchange => 5,
        Action::InquireInspect => 5,
        Action::JesterDisorder => 15,
        Action::SocialistShare => 20,
        Action::Coup => 10,
    }
}

/// How long the server should wait before sending the bot's command, in ms
/// (original: 1.5-4 s depending on the phase).
pub fn suggested_delay_ms<R: Rng + ?Sized>(rng: &mut R, state: &GameState) -> u64 {
    let (lo, span) = match &state.phase {
        Phase::AwaitingAction => (2000, 2000),
        Phase::Response(_) => (1500, 2000),
        Phase::Loss(_) | Phase::ReactiveTax(_) => (1500, 1500),
        _ => (2000, 2000),
    };
    lo + rng::below(rng, span) as u64
}

/// The command `me` would send now, if any.
pub fn decide<R: Rng + ?Sized>(s: &GameState, me: &str, rng: &mut R) -> Option<Command> {
    let mi = s.players.iter().position(|p| p.id == me)?;
    if !s.players[mi].is_alive() {
        return None;
    }
    match &s.phase {
        Phase::AwaitingAction => decide_action(s, mi, rng),
        Phase::Response(p) => decide_response(s, mi, p, rng),
        Phase::Loss(l) => {
            if l.player != me {
                return None;
            }
            let live = s.players[mi].live_slots();
            rng::pick(rng, &live).map(|&i| Command::ChooseLoss { card_index: i })
        }
        Phase::Exchange(x) => {
            if x.player != me {
                return None;
            }
            // Original bot: keep the first `keep` pool entries.
            Some(Command::ChooseExchange { pool_indices: (0..x.keep).collect() })
        }
        Phase::EstateClaim(e) => {
            if e.eliminated == me || e.passed.iter().any(|p| p == me) {
                return None;
            }
            Some(Command::EstateClaim { claim: rng::chance(rng, 0.5) })
        }
        Phase::ReactiveTax(r) => {
            if r.actor == me || r.responded.iter().any(|p| p == me) {
                return None;
            }
            Some(Command::ReactiveTax {
                claim: r.claimed_by.is_none() && rng::chance(rng, 0.4),
            })
        }
        Phase::Inspect(i) => {
            if i.actor != me {
                return None;
            }
            Some(Command::InspectDecision { force_swap: rng::chance(rng, 0.4) })
        }
        Phase::JesterSwap(j) => {
            if j.actor != me {
                return None;
            }
            let live = s.players[mi].live_slots();
            let hand = *rng::pick(rng, &live)?;
            Some(Command::JesterSwap { keep_temp: rng::below(rng, 2), replace_hand_index: hand })
        }
        Phase::SocialistShare(sp) => match sp.stage {
            SocialistStage::Opponents => {
                if !sp.opponents.iter().any(|o| o == me) || sp.choices.iter().any(|c| c.player == me)
                {
                    return None;
                }
                // Prefer giving a coin over a card.
                if s.players[mi].coins > 0 {
                    Some(Command::SocialistGive { give: SocialistGive::Coin })
                } else {
                    let live = s.players[mi].live_slots();
                    rng::pick(rng, &live).map(|&h| Command::SocialistGive {
                        give: SocialistGive::Card { hand_index: h },
                    })
                }
            }
            SocialistStage::Actor => {
                if sp.actor != me {
                    return None;
                }
                let mut ids: Vec<u8> = sp.pool.iter().map(|e| e.id).collect();
                rng::shuffle(rng, &mut ids);
                ids.truncate(sp.must_keep);
                Some(Command::SocialistKeep { pool_ids: ids })
            }
        },
        Phase::GameOver { .. } => None,
    }
}

fn decide_action<R: Rng + ?Sized>(s: &GameState, mi: usize, rng: &mut R) -> Option<Command> {
    if s.turn_index != mi {
        return None;
    }
    let me = &s.players[mi];
    let opponents: Vec<&Player> =
        s.players.iter().enumerate().filter(|(i, p)| *i != mi && p.is_alive()).map(|(_, p)| p).collect();
    if opponents.is_empty() {
        return None;
    }
    let random_opp = rng::pick(rng, &opponents)?.id.clone();
    let th = thresholds(s.config.extended_mode);

    if me.coins >= th.must_coup {
        return Some(Command::TakeAction {
            action: Action::Coup,
            target: Some(random_opp),
            tax_role: None,
        });
    }

    // Candidate actions = whatever the menu says is enabled (handles roles, coins, taxes).
    let menu = s.action_menu(&me.id);
    let mut pool: Vec<Action> = Vec::new();
    for info in menu.iter().filter(|i| i.enabled) {
        // Original only considered Coup when it could afford it (always true if enabled)
        // and treated Inquisitor as "exchange" in its candidate list; both inquisitor
        // actions are allowed here.
        for _ in 0..action_weight(info.action) {
            pool.push(info.action);
        }
    }
    let action = *rng::pick(rng, &pool)?;

    let target = if needs_target(action) {
        if action == Action::Steal || action == Action::Invoice {
            // Prefer victims who actually have coins.
            let rich: Vec<&&Player> = opponents.iter().filter(|p| p.coins > 0).collect();
            match rng::pick(rng, &rich) {
                Some(p) => Some(p.id.clone()),
                None => Some(random_opp),
            }
        } else {
            Some(random_opp)
        }
    } else {
        None
    };
    let tax_role = if action == Action::TaxAssignment {
        rng::pick(rng, &s.roles_in_play).copied()
    } else {
        None
    };
    Some(Command::TakeAction { action, target, tax_role })
}

fn decide_response<R: Rng + ?Sized>(
    s: &GameState,
    mi: usize,
    p: &Pending,
    rng: &mut R,
) -> Option<Command> {
    let me = &s.players[mi];
    if me.id == p.claimant() || p.passes.contains(&me.id) {
        return None;
    }
    let roll = (rng.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
    match p.stage {
        Stage::Action => {
            let is_target = matches!(&p.kind, PendingKind::Action { target: Some(t), .. } if *t == me.id);
            // Deflect an assassination aimed at me (30%).
            if let PendingKind::Action { action: Action::Assassinate, .. } = &p.kind {
                if is_target && p.can_deflect && me.coins >= CONTESSA_DEFLECT_COST && roll < 0.3 {
                    let options: Vec<&Player> = s
                        .players
                        .iter()
                        .filter(|x| x.is_alive() && x.id != me.id && x.id != p.actor)
                        .collect();
                    if let Some(t) = rng::pick(rng, &options) {
                        return Some(Command::Deflect { target: t.id.clone() });
                    }
                }
            }
            // Block (30%) if allowed for me.
            if p.may_block(&me.id) && roll < 0.3 {
                if let Some(&role) = p.block_roles.first() {
                    return Some(Command::Block { role });
                }
            }
            // Anyone may try to block Foreign Aid (15%).
            if matches!(&p.kind, PendingKind::Action { action: Action::ForeignAid, .. })
                && p.may_block(&me.id)
                && roll < 0.15
            {
                if let Some(&role) = p.block_roles.first() {
                    return Some(Command::Block { role });
                }
            }
            // Challenge a claim (10%).
            if roll < 0.1 && p.claim.is_some() {
                return Some(Command::Challenge);
            }
            Some(Command::Pass)
        }
        Stage::Deflect => {
            let is_deflect_target =
                p.deflect.as_ref().map(|d| d.target == me.id).unwrap_or(false);
            let chance = if is_deflect_target { 0.4 } else { 0.1 };
            if roll < chance {
                Some(Command::Challenge)
            } else {
                Some(Command::Pass)
            }
        }
        Stage::Block => {
            if roll < 0.15 {
                Some(Command::ChallengeBlock)
            } else {
                Some(Command::Pass)
            }
        }
    }
}
