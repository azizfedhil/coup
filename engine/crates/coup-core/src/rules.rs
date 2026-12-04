//! Static rules: which role an action claims, who may block it, coin thresholds,
//! role selection. Pure functions, no state mutation.
//!
//! Source of truth in the JS original: `_coupGetDynamic`, `_coupActionClaim`,
//! `_coupSelectRoles` (coup_logic.js) and the `claims` / `blockRoles` tables inside
//! `_onlineCoupStartPending` (coup_online.js).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rng::{self, Rng};
use crate::types::*;

pub const CONTESSA_DEFLECT_COST: u32 = 2;
pub const STARTING_COINS: u32 = 2;
pub const STARTING_CARDS: usize = 2;
pub const DECK_COPIES: usize = 3;
pub const BANK_BASE: u32 = 50;
pub const SPECULATOR_CAP: u32 = 5;
pub const STEAL_AMOUNT: u32 = 2;
pub const CUSTOMS_PRE_TAX: u32 = 1;
pub const REACTIVE_TAX_ASSASSINATION: u32 = 2;
pub const REACTIVE_TAX_COUP: u32 = 3;
pub const REACTIVE_TAX_CONTESSA_BLOCK: u32 = 1;
pub const MIN_PLAYERS: usize = 2;
/// 15 cards - 2 per player must stay >= 3 so Exchange/Jester always have material.
/// (The original had no explicit cap.)
pub const MAX_PLAYERS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Thresholds {
    pub coup: u32,
    pub assassinate: u32,
    /// At or above this many coins the only legal action is Coup.
    pub must_coup: u32,
}

pub fn thresholds(extended: bool) -> Thresholds {
    if extended {
        Thresholds { coup: 14, assassinate: 6, must_coup: 20 }
    } else {
        Thresholds { coup: 7, assassinate: 3, must_coup: 10 }
    }
}

/// Role set for a game: Assassin + Contessa + one random member of each family.
pub fn select_roles<R: Rng + ?Sized>(rng: &mut R) -> Vec<Role> {
    const DUKE_FAMILY: [Role; 3] = [Role::Duke, Role::Bureaucrat, Role::Speculator];
    const AMB_FAMILY: [Role; 4] = [Role::Ambassador, Role::Inquisitor, Role::Jester, Role::Socialist];
    const CAPTAIN_FAMILY: [Role; 3] = [Role::Captain, Role::Lawyer, Role::CustomsOfficer];
    vec![
        Role::Assassin,
        CAPTAIN_FAMILY[rng::below(rng, CAPTAIN_FAMILY.len())],
        Role::Contessa,
        DUKE_FAMILY[rng::below(rng, DUKE_FAMILY.len())],
        AMB_FAMILY[rng::below(rng, AMB_FAMILY.len())],
    ]
}

/// A valid custom role set has Assassin, Contessa and exactly one role per family.
pub fn validate_roles(roles: &[Role]) -> bool {
    let count = |f: Family| roles.iter().filter(|r| r.family() == Some(f)).count();
    roles.len() == 5
        && roles.contains(&Role::Assassin)
        && roles.contains(&Role::Contessa)
        && count(Family::Duke) == 1
        && count(Family::Ambassador) == 1
        && count(Family::Captain) == 1
}

/// The family members in play (`_coupGetDynamic`). Falls back to the base role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dynamic {
    pub duke_role: Role,
    pub amb_role: Role,
    pub captain_role: Role,
}

pub fn dynamic(roles: &[Role]) -> Dynamic {
    let find = |f: Family, default: Role| {
        roles.iter().copied().find(|r| r.family() == Some(f)).unwrap_or(default)
    };
    Dynamic {
        duke_role: find(Family::Duke, Role::Duke),
        amb_role: find(Family::Ambassador, Role::Ambassador),
        captain_role: find(Family::Captain, Role::Captain),
    }
}

/// Role claimed by an action (None = Income / Foreign Aid / Coup).
pub fn action_claim(action: Action) -> Option<Role> {
    match action {
        Action::Income | Action::ForeignAid | Action::Coup => None,
        Action::Tax => Some(Role::Duke),
        Action::BureaucratTax => Some(Role::Bureaucrat),
        Action::SpeculatorGamble => Some(Role::Speculator),
        Action::Assassinate => Some(Role::Assassin),
        Action::Exchange => Some(Role::Ambassador),
        Action::InquireExchange | Action::InquireInspect => Some(Role::Inquisitor),
        Action::JesterDisorder => Some(Role::Jester),
        Action::SocialistShare => Some(Role::Socialist),
        Action::Steal => Some(Role::Captain),
        Action::Invoice => Some(Role::Lawyer),
        Action::TaxAssignment => Some(Role::CustomsOfficer),
    }
}

/// Is this action usable with the roles in play?
pub fn action_available(action: Action, roles: &[Role]) -> bool {
    match action_claim(action) {
        None => true,
        Some(role) => role == Role::Assassin || roles.contains(&role),
    }
}

pub fn needs_target(action: Action) -> bool {
    matches!(
        action,
        Action::Assassinate
            | Action::Coup
            | Action::Steal
            | Action::Invoice
            | Action::BureaucratTax
            | Action::InquireInspect
            | Action::JesterDisorder
    )
}

/// Roles that may be claimed to block `action` (empty = unblockable).
///
/// Faithful to the online table:
/// * Foreign Aid  -> the Duke-family role in play (Duke / Bureaucrat / Speculator)
/// * Assassinate  -> Contessa
/// * Invoice      -> the Ambassador-family role in play
/// * Steal, Inquire Exchange, Inquire Inspect, Socialist Share
///                -> "steal blockers": the Captain-family role + Ambassador-family role,
///                   or only Customs Officer when that is the Captain-family role
/// * Jester       -> Jester
/// * Tax Assignment, Coup, Income and the other claimed actions -> unblockable
pub fn block_roles(action: Action, roles: &[Role]) -> Vec<Role> {
    let dyn_ = dynamic(roles);
    match action {
        Action::ForeignAid => vec![dyn_.duke_role],
        Action::Assassinate => vec![Role::Contessa],
        Action::Invoice => vec![dyn_.amb_role],
        Action::JesterDisorder => vec![Role::Jester],
        Action::Steal
        | Action::InquireExchange
        | Action::InquireInspect
        | Action::SocialistShare => {
            if dyn_.captain_role == Role::CustomsOfficer {
                vec![Role::CustomsOfficer]
            } else {
                vec![dyn_.captain_role, dyn_.amb_role]
            }
        }
        _ => vec![],
    }
}

// ─────────────────────────────────────────────────────────────
// Action menu for UIs (which buttons are enabled and why not)
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum DisabledReason {
    NotYourTurn,
    MustCoup,
    NotEnoughCoins,
    NoTargets,
    CannotAffordTax,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct ActionInfo {
    pub action: Action,
    pub claim: Option<Role>,
    pub needs_target: bool,
    /// Coins paid up front (assassinate / coup). Refunded if a bluff is caught
    /// for assassinate; never refunded for coup (it can't be challenged).
    pub cost: u32,
    pub enabled: bool,
    pub reason: Option<DisabledReason>,
}

impl GameState {
    /// Whether a player is allowed to redirect the current assassination.
    // keep in sync with cmd_deflect
    pub fn may_deflect(&self, player: &str) -> bool {
        let Some(deflector) = self.players.iter().find(|candidate| candidate.id == player) else {
            return false;
        };
        let Phase::Response(pending) = &self.phase else {
            return false;
        };
        let is_targeted_assassination = matches!(
            &pending.kind,
            PendingKind::Action { action: Action::Assassinate, target: Some(target), .. }
                if target == player
        );
        pending.stage == Stage::Action
            && pending.can_deflect
            && is_targeted_assassination
            && deflector.coins >= CONTESSA_DEFLECT_COST
            && self.players.iter().any(|candidate| {
                candidate.is_alive() && candidate.id != player && candidate.id != pending.actor
            })
    }

    /// Customs-Officer pre-placed taxes that apply to a claim of `role`
    /// (indices of officers who are still alive).
    pub fn active_tax_officers(&self, role: Role) -> Vec<usize> {
        self.tax_assignments
            .iter()
            .filter(|t| t.role == role)
            .filter_map(|t| self.players.iter().position(|p| p.id == t.officer))
            .filter(|&i| self.players[i].is_alive())
            .collect()
    }

    /// Menu for `player` as the turn player. Safe to call for anyone.
    pub fn action_menu(&self, player: &str) -> Vec<ActionInfo> {
        let th = thresholds(self.config.extended_mode);
        let pi = self.players.iter().position(|p| p.id == player);
        let my_turn =
            matches!(self.phase, Phase::AwaitingAction) && pi == Some(self.turn_index);
        let coins = pi.map(|i| self.players[i].coins).unwrap_or(0);
        let other_alive = self
            .players
            .iter()
            .enumerate()
            .filter(|(i, p)| Some(*i) != pi && p.is_alive())
            .count();
        let mut out = Vec::new();
        for &action in Action::ALL.iter() {
            if !action_available(action, &self.roles_in_play) {
                continue;
            }
            let cost = match action {
                Action::Assassinate => th.assassinate,
                Action::Coup => th.coup,
                _ => 0,
            };
            let claim = action_claim(action);
            let tax = claim.map(|c| self.active_tax_officers(c).len() as u32).unwrap_or(0);
            let reason = if !my_turn {
                Some(DisabledReason::NotYourTurn)
            } else if coins >= th.must_coup && action != Action::Coup {
                Some(DisabledReason::MustCoup)
            } else if coins < cost {
                Some(DisabledReason::NotEnoughCoins)
            } else if needs_target(action) && other_alive == 0 {
                Some(DisabledReason::NoTargets)
            } else if coins < cost + tax {
                Some(DisabledReason::CannotAffordTax)
            } else {
                None
            };
            out.push(ActionInfo {
                action,
                claim,
                needs_target: needs_target(action),
                cost,
                enabled: reason.is_none(),
                reason,
            });
        }
        out
    }
}
