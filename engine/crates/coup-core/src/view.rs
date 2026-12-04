//! Redacted state sent to each client. The full [`GameState`] (deck, other players'
//! hands, Inspect/Jester secrets, ...) must NEVER leave the server; send
//! `state.view_for(Some(player_id))` instead. Use `view_for(None)` for spectators.
//!
//! The original shipped the full state (including the deck and every hand) to every
//! browser and merely hid it in the UI.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rules::{thresholds, ActionInfo, Thresholds};
use crate::types::*;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct CardView {
    /// `None` = hidden face-down card of someone else.
    pub role: Option<Role>,
    pub lost: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PlayerView {
    pub id: PlayerId,
    pub name: String,
    pub is_bot: bool,
    pub coins: u32,
    pub alive: bool,
    pub hand: Vec<CardView>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum PendingKindView {
    Action {
        action: Action,
        target: Option<PlayerId>,
        tax_role: Option<Role>,
    },
    ReactiveTax { original_actor: PlayerId, amount: u32 },
    EstateClaim { eliminated: PlayerId, coins: u32 },
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct ExchangeCardView {
    pub role: Role,
    pub from_deck: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct JesterTempView {
    pub role: Role,
    pub from_deck: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct SocialistOptions {
    pub can_give_coin: bool,
    /// Your live cards you may hand over: (hand index, role).
    pub cards: Vec<(usize, Role)>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PoolEntryView {
    pub id: u8,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum PhaseView {
    AwaitingAction,
    Response {
        stage: Stage,
        kind: PendingKindView,
        actor: PlayerId,
        claim: Option<Role>,
        blockable: bool,
        block_roles: Vec<Role>,
        /// Who may still object (alive, not the claimant).
        responders: Vec<PlayerId>,
        passes: Vec<PlayerId>,
        block: Option<BlockInfo>,
        deflect: Option<DeflectInfo>,
        can_deflect: bool,
        /// Whether this viewer may open a block in the current response window.
        #[cfg_attr(feature = "serde", serde(default))]
        you_can_block: bool,
        /// Whether this viewer may redirect the pending assassination.
        #[cfg_attr(feature = "serde", serde(default))]
        you_can_deflect: bool,
    },
    Loss { player: PlayerId, reason: LossReason },
    Exchange {
        player: PlayerId,
        keep: usize,
        pool_size: usize,
        /// Only for the exchanging player.
        pool: Option<Vec<ExchangeCardView>>,
    },
    EstateClaim {
        eliminated: PlayerId,
        coins: u32,
        passed: Vec<PlayerId>,
    },
    ReactiveTax {
        event: ReactiveEvent,
        actor: PlayerId,
        amount: u32,
        responded: Vec<PlayerId>,
        claimed_by: Option<PlayerId>,
    },
    Inspect {
        actor: PlayerId,
        target: PlayerId,
        /// Only for the inspecting player.
        revealed: Option<Role>,
    },
    JesterSwap {
        actor: PlayerId,
        target: PlayerId,
        /// Only for the jester: [deck card, target's card].
        temps: Option<Vec<JesterTempView>>,
    },
    SocialistShare {
        actor: PlayerId,
        stage: SocialistStage,
        opponents: Vec<PlayerId>,
        /// Who already chose (not what).
        chosen: Vec<PlayerId>,
        /// Only for an opponent who still has to choose.
        my_options: Option<SocialistOptions>,
        /// Only for the actor in `Actor` stage (origins hidden).
        pool: Option<Vec<PoolEntryView>>,
        must_keep: usize,
    },
    GameOver { winner: Option<PlayerId> },
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct GameView {
    pub you: Option<PlayerId>,
    pub revision: u64,
    pub phase_id: u64,
    pub deadline_ms: Option<u64>,
    pub roles_in_play: Vec<Role>,
    pub extended_mode: bool,
    pub thresholds: Thresholds,
    pub players: Vec<PlayerView>,
    pub turn_player: PlayerId,
    pub deck_count: usize,
    pub bank_coins: u32,
    pub tax_assignments: Vec<TaxAssignment>,
    pub phase: PhaseView,
    /// Players whose input the game is currently waiting for.
    pub waiting_on: Vec<PlayerId>,
    /// Actions available to this viewer, with disabled reasons for the current phase.
    #[cfg_attr(feature = "serde", serde(default))]
    pub actions: Vec<ActionInfo>,
}

impl GameState {
    /// Players the game is currently waiting on (for "waiting for X" UI, bot scheduling).
    pub fn waiting_on(&self) -> Vec<PlayerId> {
        let alive: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|p| p.is_alive())
            .map(|p| p.id.clone())
            .collect();
        match &self.phase {
            Phase::AwaitingAction => vec![self.players[self.turn_index].id.clone()],
            Phase::Response(p) => {
                let claimant = p.claimant();
                alive
                    .into_iter()
                    .filter(|id| *id != claimant && !p.passes.contains(id))
                    .collect()
            }
            Phase::Loss(l) => vec![l.player.clone()],
            Phase::Exchange(x) => vec![x.player.clone()],
            Phase::EstateClaim(e) => alive
                .into_iter()
                .filter(|id| *id != e.eliminated && !e.passed.contains(id))
                .collect(),
            Phase::ReactiveTax(r) => {
                if r.claimed_by.is_some() {
                    Vec::new()
                } else {
                    alive
                        .into_iter()
                        .filter(|id| *id != r.actor && !r.responded.contains(id))
                        .collect()
                }
            }
            Phase::Inspect(i) => vec![i.actor.clone()],
            Phase::JesterSwap(j) => vec![j.actor.clone()],
            Phase::SocialistShare(s) => match s.stage {
                SocialistStage::Opponents => s
                    .opponents
                    .iter()
                    .filter(|o| !s.choices.iter().any(|c| c.player == **o))
                    .cloned()
                    .collect(),
                SocialistStage::Actor => vec![s.actor.clone()],
            },
            Phase::GameOver { .. } => Vec::new(),
        }
    }

    pub fn view_for(&self, viewer: Option<&str>) -> GameView {
        let is = |id: &PlayerId| viewer == Some(id.as_str());
        let players = self
            .players
            .iter()
            .map(|p| {
                let me = viewer == Some(p.id.as_str());
                PlayerView {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    is_bot: p.is_bot,
                    coins: p.coins,
                    alive: p.is_alive(),
                    hand: p
                        .hand
                        .iter()
                        .map(|c| CardView {
                            role: if me || c.lost { Some(c.role) } else { None },
                            lost: c.lost,
                        })
                        .collect(),
                }
            })
            .collect();

        let phase = match &self.phase {
            Phase::AwaitingAction => PhaseView::AwaitingAction,
            Phase::Response(p) => {
                let claimant = p.claimant();
                let responders = self
                    .players
                    .iter()
                    .filter(|x| x.is_alive() && x.id != claimant)
                    .map(|x| x.id.clone())
                    .collect();
                let kind = match &p.kind {
                    PendingKind::Action { action, target, tax_role } => PendingKindView::Action {
                        action: *action,
                        target: target.clone(),
                        tax_role: *tax_role,
                    },
                    PendingKind::ReactiveTax { original_actor, amount, .. } => {
                        PendingKindView::ReactiveTax {
                            original_actor: original_actor.clone(),
                            amount: *amount,
                        }
                    }
                    PendingKind::EstateClaim { eliminated, coins, .. } => {
                        PendingKindView::EstateClaim {
                            eliminated: eliminated.clone(),
                            coins: *coins,
                        }
                    }
                };
                PhaseView::Response {
                    stage: p.stage,
                    kind,
                    actor: p.actor.clone(),
                    claim: p.claim,
                    blockable: p.blockable,
                    block_roles: p.block_roles.clone(),
                    responders,
                    passes: p.passes.clone(),
                    block: p.block.clone(),
                    deflect: p.deflect.clone(),
                    can_deflect: p.can_deflect,
                    you_can_block: viewer.map_or(false, |v| p.may_block(v)),
                    you_can_deflect: viewer.map_or(false, |v| self.may_deflect(v)),
                }
            }
            Phase::Loss(l) => PhaseView::Loss { player: l.player.clone(), reason: l.reason },
            Phase::Exchange(x) => PhaseView::Exchange {
                player: x.player.clone(),
                keep: x.keep,
                pool_size: x.pool.len(),
                pool: if is(&x.player) {
                    Some(
                        x.pool
                            .iter()
                            .map(|c| ExchangeCardView {
                                role: c.role,
                                from_deck: c.hand_index.is_none(),
                            })
                            .collect(),
                    )
                } else {
                    None
                },
            },
            Phase::EstateClaim(e) => PhaseView::EstateClaim {
                eliminated: e.eliminated.clone(),
                coins: e.coins,
                passed: e.passed.clone(),
            },
            Phase::ReactiveTax(r) => PhaseView::ReactiveTax {
                event: r.event,
                actor: r.actor.clone(),
                amount: r.amount,
                responded: r.responded.clone(),
                claimed_by: r.claimed_by.clone(),
            },
            Phase::Inspect(i) => PhaseView::Inspect {
                actor: i.actor.clone(),
                target: i.target.clone(),
                revealed: if is(&i.actor) { Some(i.revealed) } else { None },
            },
            Phase::JesterSwap(j) => PhaseView::JesterSwap {
                actor: j.actor.clone(),
                target: j.target.clone(),
                temps: if is(&j.actor) {
                    Some(
                        j.temps
                            .iter()
                            .map(|t| JesterTempView {
                                role: t.role,
                                from_deck: matches!(t.source, TempSource::Deck),
                            })
                            .collect(),
                    )
                } else {
                    None
                },
            },
            Phase::SocialistShare(s) => {
                let chosen: Vec<PlayerId> = s.choices.iter().map(|c| c.player.clone()).collect();
                let my_options = match viewer {
                    Some(v)
                        if s.stage == SocialistStage::Opponents
                            && s.opponents.iter().any(|o| o == v)
                            && !chosen.iter().any(|c| c == v) =>
                    {
                        self.players.iter().find(|p| p.id == v).map(|p| SocialistOptions {
                            can_give_coin: p.coins > 0,
                            cards: p
                                .live_slots()
                                .into_iter()
                                .map(|i| (i, p.hand[i].role))
                                .collect(),
                        })
                    }
                    _ => None,
                };
                let pool = if s.stage == SocialistStage::Actor && is(&s.actor) {
                    Some(s.pool.iter().map(|e| PoolEntryView { id: e.id, role: e.role }).collect())
                } else {
                    None
                };
                PhaseView::SocialistShare {
                    actor: s.actor.clone(),
                    stage: s.stage,
                    opponents: s.opponents.clone(),
                    chosen,
                    my_options,
                    pool,
                    must_keep: s.must_keep,
                }
            }
            Phase::GameOver { winner } => PhaseView::GameOver { winner: winner.clone() },
        };

        GameView {
            you: viewer.map(|s| s.to_string()),
            revision: self.revision,
            phase_id: self.phase_id,
            deadline_ms: self.deadline_ms,
            roles_in_play: self.roles_in_play.clone(),
            extended_mode: self.config.extended_mode,
            thresholds: thresholds(self.config.extended_mode),
            players,
            turn_player: self.players[self.turn_index].id.clone(),
            deck_count: self.deck.len(),
            bank_coins: self.bank_coins,
            tax_assignments: self.tax_assignments.clone(),
            phase,
            waiting_on: self.waiting_on(),
            actions: viewer.map(|v| self.action_menu(v)).unwrap_or_default(),
        }
    }
}
