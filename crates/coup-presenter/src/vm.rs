//! Owned values needed by the table renderer. No platform types.

use coup_core::Action;

use crate::input::UiAction;

/// One private local hand card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandCardVm {
    /// Stable role asset id; `None` only for a malformed or redacted state.
    pub role: Option<String>,
    /// Whether this card has already been lost.
    pub lost: bool,
    /// Position in the complete hand array (lost cards included).
    pub index: usize,
}

/// One card shown on an opponent's seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardVm {
    /// Stable role asset id; `None` for a hidden live card.
    pub role: Option<String>,
    /// Whether this card is lost (its real face is then shown greyed out).
    pub lost: bool,
}

/// Turn header values.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnVm {
    /// Label above the turn player's name.
    pub turn_label: String,
    /// Name of the current turn player.
    pub name: String,
    /// Hue index of the turn player.
    pub hue: usize,
    /// Countdown label (turn time or decision time).
    pub timer_label: String,
    /// Formatted countdown (`m:ss`), empty when the phase has no timer.
    pub timer_text: String,
    /// Remaining share of the phase time, clamped to 0..1.
    pub countdown_fraction: f32,
}

/// A glance pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PillVm {
    /// Display text.
    pub label: String,
    /// Whether this is the primary (current claim) pill.
    pub primary: bool,
}

/// An opponent seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatVm {
    /// Stable player id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Status line.
    pub status: String,
    /// Hue index (seat position modulo five).
    pub hue: usize,
    /// Current coins.
    pub coins: u32,
    /// Whether this seat owns the current turn.
    pub active: bool,
    /// Whether this player is eliminated.
    pub out: bool,
    /// Cards in hand order.
    pub cards: Vec<CardVm>,
}

/// Visual state of an action button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionState {
    /// Enabled, claims a role the player holds.
    Primary,
    /// Enabled.
    Normal,
    /// Disabled by the rules (the tag explains why).
    Disabled,
}

/// Icon of an action button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionGlyphVm {
    /// Role art id.
    Role(String),
    /// Short text such as `+1` or `-7`.
    Text(String),
}

/// One entry of the action grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionVm {
    /// Engine action chosen when the button is pressed.
    pub action: Action,
    /// Icon.
    pub glyph: ActionGlyphVm,
    /// Title.
    pub label: String,
    /// Claim hint, or the disabled reason; empty when there is nothing to say.
    pub tag: String,
    /// Visual state.
    pub state: ActionState,
    /// Whether the button spans both grid columns (Coup).
    pub wide: bool,
}

/// Layout kind of a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    /// Challenge, block, deflect and pass window.
    Response,
    /// Target player selection.
    Target,
    /// Customs Officer tax role selection.
    TaxRole,
    /// Lose a card.
    Loss,
    /// Exchange pool selection.
    Exchange,
    /// Estate claim.
    EstateClaim,
    /// Reactive tax claim.
    ReactiveTax,
    /// Inspect result.
    Inspect,
    /// Jester two-step swap.
    JesterSwap,
    /// Socialist give or keep.
    Socialist,
    /// Winner and rematch.
    GameOver,
}

/// Kind of a selectable sheet item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptItemKind {
    /// Opponent row.
    Player,
    /// Role row.
    Role,
    /// Card with art.
    Card,
    /// Temporary Jester card.
    TempCard,
}

/// One row or card in a sheet body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptItemVm {
    /// Name or role name.
    pub label: String,
    /// Small caption such as the card's source.
    pub detail: Option<String>,
    /// Card art role id.
    pub role: Option<String>,
    /// Avatar hue index for player rows.
    pub hue: Option<usize>,
    /// Coin count for player rows.
    pub coins: Option<u32>,
    /// Item kind.
    pub kind: PromptItemKind,
    /// Whether the item is currently selected.
    pub selected: bool,
    /// Whether the item cannot be chosen.
    pub disabled: bool,
    /// What a tap on this item means; `None` for inert items.
    pub action: Option<UiAction>,
}

/// Button appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// Primary confirm or accept.
    Primary,
    /// Neutral choice.
    Normal,
    /// Challenge or destructive choice.
    Danger,
    /// Small secondary chip such as a block role.
    Chip,
}

/// One button of a sheet. `UiAction::Button(n)` addresses buttons in vector order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptButtonVm {
    /// Label.
    pub label: String,
    /// Appearance.
    pub kind: ButtonKind,
    /// Whether it can be pressed.
    pub enabled: bool,
    /// Buttons sharing a row number are laid out side by side, lowest row first.
    pub row: u8,
}

/// Countdown shown in a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct CountdownVm {
    /// Label (decision time).
    pub label: String,
    /// Formatted remaining time.
    pub text: String,
    /// Remaining share, clamped to 0..1.
    pub fraction: f32,
}

/// One responder in the pass-progress row of a Response sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressChipVm {
    /// Responder name.
    pub name: String,
    /// Responder hue index.
    pub hue: usize,
    /// Whether the responder already passed.
    pub done: bool,
}

/// A modal sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct PromptVm {
    /// Layout kind.
    pub kind: PromptKind,
    /// Title.
    pub title: String,
    /// One muted context line.
    pub context: Option<String>,
    /// Large role card art id.
    pub role: Option<String>,
    /// Large text glyph used when a claim has no role card (for example `+2`).
    pub glyph: Option<String>,
    /// Avatar hue index shown beside the title.
    pub hue: Option<usize>,
    /// Countdown, when the phase has a timer.
    pub countdown: Option<CountdownVm>,
    /// Body items.
    pub items: Vec<PromptItemVm>,
    /// Pass-progress chips (Response only).
    pub progress: Vec<ProgressChipVm>,
    /// Buttons in contract order.
    pub buttons: Vec<PromptButtonVm>,
    /// Sub-step of a multi-step sheet.
    pub step: usize,
}

/// Everything the Table screen draws.
#[derive(Clone, Debug, PartialEq)]
pub struct TableVm {
    /// The local player's full hand.
    pub hand: Vec<HandCardVm>,
    /// The local player's coins.
    pub my_coins: u32,
    /// Whether the local player is eliminated.
    pub i_am_out: bool,
    /// Turn header.
    pub turn: TurnVm,
    /// Cards left in the deck.
    pub deck: usize,
    /// Coins in the bank.
    pub bank: u32,
    /// Glance pills, current claim first.
    pub pills: Vec<PillVm>,
    /// Opponents in turn order starting after the local player.
    pub seats: Vec<SeatVm>,
    /// Latest public event line.
    pub event: String,
    /// Waiting banner text, when a sheet is not open for the local player.
    pub banner: Option<String>,
    /// Remaining time shown beside the banner.
    pub banner_timer: Option<String>,
    /// Action grid.
    pub actions: Vec<ActionVm>,
    /// Open sheet, if any.
    pub prompt: Option<PromptVm>,
    /// Transient rejection toast.
    pub toast: Option<String>,
}
