//! # coup-core
//!
//! Platform-independent, **server-authoritative** rules engine for Coup (the Tunisian
//! "كول وبوّع" variant with expansion roles), extracted from the JavaScript
//! implementation (`coup_logic.js` + `coup_online.js`).
//!
//! It contains **no I/O, no UI, no clock and no global RNG**:
//!
//! ```text
//!  clients (GPUI / iOS / Android)           server (this crate lives here)
//!  ───────────────────────────────          ───────────────────────────────
//!  Command  ───────────────────────────►    GameState::apply(player, cmd, ..)
//!  ◄───────────────  GameView + Events      GameState::view_for(player)
//!                                           GameState::tick(now)   (timeouts)
//!                                           bot::decide(..)        (AI seats)
//! ```
//!
//! Clients never see the full [`GameState`]; they get a redacted [`view::GameView`]
//! and a list of public [`Event`]s per command (for animations, sounds, the log).
//!
//! See `docs/RULES.md` for the full rules as implemented and every deliberate
//! deviation from the original code.

pub mod bot;
pub mod engine;
pub mod rng;
pub mod rules;
pub mod types;
pub mod view;

pub use rng::{Rng, SplitMix64};
pub use rules::{
    action_available, action_claim, block_roles, dynamic, needs_target, select_roles, thresholds,
    ActionInfo, DisabledReason, Dynamic, Thresholds,
};
pub use types::*;
pub use view::{GameView, PhaseView, PlayerView};
