//! UI-independent presentation and input mapping for a local or remote Coup game.
//!
//! The renderer never decides game rules: it draws a [`TableVm`] produced by
//! [`Presenter::present`] and reports taps as [`UiAction`] values.

#![warn(missing_docs)]

mod common;
/// Role names and action titles loaded from the shared engine content file.
pub mod content;
mod events;
/// Input actions and presenter-owned selection state.
pub mod input;
/// Redacted client snapshot to table view-model conversion.
pub mod present;
mod prompts;
/// Localized labels and placeholder helpers.
pub mod strings;
/// Plain owned values consumed by a platform renderer.
pub mod vm;

pub use input::{Nav, UiAction};
pub use present::Presenter;
pub use vm::{
    ActionGlyphVm, ActionState, ActionVm, ButtonKind, CardVm, CountdownVm, HandCardVm, PillVm,
    ProgressChipVm, PromptButtonVm, PromptItemKind, PromptItemVm, PromptKind, PromptVm, SeatVm,
    TableVm, TurnVm,
};
