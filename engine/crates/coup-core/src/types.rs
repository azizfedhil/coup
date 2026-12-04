//! All wire/state types. Everything here is plain data (serde-friendly) so the same
//! JSON can be persisted by the server and consumed by Windows/iOS/Android clients.
//!
//! Naming matches the original JS ids (`duke`, `customsOfficer`, `foreignAid`, ...)
//! when serialized, so existing assets/translation keys keep working.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub type PlayerId = String;

// ─────────────────────────────────────────────────────────────
// Roles & actions
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum Role {
    // Base game
    Duke,
    Assassin,
    Contessa,
    Ambassador,
    Captain,
    // Expansion roles (one family member replaces the base role each game)
    Bureaucrat,
    Speculator,
    Inquisitor,
    Jester,
    Socialist,
    Lawyer,
    CustomsOfficer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Duke,
    Ambassador,
    Captain,
}

impl Role {
    pub const ALL: [Role; 12] = [
        Role::Duke,
        Role::Assassin,
        Role::Contessa,
        Role::Ambassador,
        Role::Captain,
        Role::Bureaucrat,
        Role::Speculator,
        Role::Inquisitor,
        Role::Jester,
        Role::Socialist,
        Role::Lawyer,
        Role::CustomsOfficer,
    ];

    /// Stable string id (matches JS ids and asset file names).
    pub fn id(self) -> &'static str {
        match self {
            Role::Duke => "duke",
            Role::Assassin => "assassin",
            Role::Contessa => "contessa",
            Role::Ambassador => "ambassador",
            Role::Captain => "captain",
            Role::Bureaucrat => "bureaucrat",
            Role::Speculator => "speculator",
            Role::Inquisitor => "inquisitor",
            Role::Jester => "jester",
            Role::Socialist => "socialist",
            Role::Lawyer => "lawyer",
            Role::CustomsOfficer => "customsOfficer",
        }
    }

    pub fn from_id(s: &str) -> Option<Role> {
        Role::ALL.iter().copied().find(|r| r.id() == s)
    }

    /// Each game uses exactly one role from each family (plus Assassin + Contessa).
    pub fn family(self) -> Option<Family> {
        match self {
            Role::Duke | Role::Bureaucrat | Role::Speculator => Some(Family::Duke),
            Role::Ambassador | Role::Inquisitor | Role::Jester | Role::Socialist => {
                Some(Family::Ambassador)
            }
            Role::Captain | Role::Lawyer | Role::CustomsOfficer => Some(Family::Captain),
            Role::Assassin | Role::Contessa => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum Action {
    // Never claimed, never challengeable
    Income,
    ForeignAid, // blockable
    Coup,       // unblockable
    // Claimed
    Tax,              // Duke
    BureaucratTax,    // Bureaucrat
    SpeculatorGamble, // Speculator
    Assassinate,      // Assassin
    Exchange,         // Ambassador
    InquireExchange,  // Inquisitor
    InquireInspect,   // Inquisitor
    JesterDisorder,   // Jester
    SocialistShare,   // Socialist
    Steal,            // Captain
    Invoice,          // Lawyer
    TaxAssignment,    // Customs Officer
}

impl Action {
    pub const ALL: [Action; 15] = [
        Action::Income,
        Action::ForeignAid,
        Action::Coup,
        Action::Tax,
        Action::BureaucratTax,
        Action::SpeculatorGamble,
        Action::Assassinate,
        Action::Exchange,
        Action::InquireExchange,
        Action::InquireInspect,
        Action::JesterDisorder,
        Action::SocialistShare,
        Action::Steal,
        Action::Invoice,
        Action::TaxAssignment,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Action::Income => "income",
            Action::ForeignAid => "foreignAid",
            Action::Coup => "coup",
            Action::Tax => "tax",
            Action::BureaucratTax => "bureaucratTax",
            Action::SpeculatorGamble => "speculatorGamble",
            Action::Assassinate => "assassinate",
            Action::Exchange => "exchange",
            Action::InquireExchange => "inquireExchange",
            Action::InquireInspect => "inquireInspect",
            Action::JesterDisorder => "jesterDisorder",
            Action::SocialistShare => "socialistShare",
            Action::Steal => "steal",
            Action::Invoice => "invoice",
            Action::TaxAssignment => "taxAssignment",
        }
    }
}

// ─────────────────────────────────────────────────────────────
// Config & table state
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "camelCase", default)
)]
pub struct Config {
    /// Doubles every threshold: coup 14, assassinate 6, forced coup at 20.
    pub extended_mode: bool,
    /// Time to take a turn action. Expiry => automatic Income (+1).
    /// (Original: 1..=5 minutes, default 1.)
    pub action_seconds: u32,
    /// Challenge/block window. Original online value: 30 s.
    pub response_seconds: u32,
    /// Time for single-player choices (lose a card, exchange, inspect, ...).
    /// NEW: the original had no timeout here, so one AFK player froze the table.
    pub decision_seconds: u32,
    /// Force a specific role set (must be Assassin, Contessa + one of each family).
    /// `None` = random like the original.
    pub fixed_roles: Option<Vec<Role>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            extended_mode: false,
            action_seconds: 60,
            response_seconds: 30,
            decision_seconds: 60,
            fixed_roles: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct NewPlayer {
    pub id: PlayerId,
    pub name: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub is_bot: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Card {
    pub role: Role,
    pub lost: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub is_bot: bool,
    pub coins: u32,
    pub hand: Vec<Card>,
}

impl Player {
    pub fn is_alive(&self) -> bool {
        self.hand.iter().any(|c| !c.lost)
    }
    /// Hand indices of face-down (still alive) cards.
    pub fn live_slots(&self) -> Vec<usize> {
        self.hand
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.lost)
            .map(|(i, _)| i)
            .collect()
    }
    pub fn holds(&self, role: Role) -> bool {
        self.hand.iter().any(|c| !c.lost && c.role == role)
    }
}

/// Customs Officer's pre-placed tax: anyone who *claims* `role` for a turn action
/// pays the officer 1 coin. Expires when the officer's next turn begins
/// (or when the officer is eliminated).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct TaxAssignment {
    pub role: Role,
    pub officer: PlayerId,
    pub officer_turn_index: usize,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct GameState {
    pub config: Config,
    pub roles_in_play: Vec<Role>,
    /// Court deck (top = last element). Hidden from clients.
    pub deck: Vec<Role>,
    pub players: Vec<Player>,
    pub turn_index: usize,
    /// Informational only: it never blocks gains (matches the original, which clamps at 0).
    pub bank_coins: u32,
    pub tax_assignments: Vec<TaxAssignment>,
    pub phase: Phase,
    /// Bumps every time a *new* decision window opens. Send it back with commands to
    /// reject stale clicks (see `GameState::apply`).
    pub phase_id: u64,
    /// Absolute server time (ms) when the current phase times out.
    pub deadline_ms: Option<u64>,
    /// Bumps on every successful `apply`/`tick` (use for sync / optimistic concurrency).
    pub revision: u64,
}

impl GameState {
    pub fn player(&self, id: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }
    pub fn alive_players(&self) -> Vec<&Player> {
        self.players.iter().filter(|p| p.is_alive()).collect()
    }
    pub fn turn_player(&self) -> &Player {
        &self.players[self.turn_index]
    }
    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::GameOver { .. })
    }
}

// ─────────────────────────────────────────────────────────────
// Phases (exactly one is active at a time)
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum Phase {
    /// Turn player must pick an action.
    AwaitingAction,
    /// Challenge / block / deflect window.
    Response(Pending),
    /// A player must choose which card to lose.
    Loss(PendingLoss),
    /// Ambassador / Inquisitor exchange choice.
    Exchange(PendingExchange),
    /// Lawyer: a player was eliminated holding coins; anyone may claim the estate.
    EstateClaim(PendingEstate),
    /// Customs Officer reaction window (after assassination / coup / Contessa block).
    ReactiveTax(PendingReactiveTax),
    /// Inquisitor saw a card and decides whether to force a swap.
    Inspect(PendingInspect),
    /// Jester picks which of two cards to keep.
    JesterSwap(PendingJester),
    /// Socialist: opponents give coin/card, then the actor picks from the pool.
    SocialistShare(PendingSocialist),
    GameOver { winner: Option<PlayerId> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum Stage {
    /// Claim is open to challenge; the action may be blocked.
    Action,
    /// Someone blocked; the block claim is open to challenge.
    Block,
    /// Contessa deflected an assassination; the deflection claim is open to challenge.
    Deflect,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum PendingKind {
    Action {
        action: Action,
        target: Option<PlayerId>,
        /// Only for `TaxAssignment`: the role being taxed.
        tax_role: Option<Role>,
    },
    /// A player claimed Customs Officer to collect a reactive tax from `original_actor`.
    ReactiveTax {
        original_actor: PlayerId,
        amount: u32,
        then: Next,
    },
    /// A player claimed Lawyer to inherit an eliminated player's coins.
    EstateClaim {
        eliminated: PlayerId,
        coins: u32,
        then: Next,
    },
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BlockInfo {
    pub blocker: PlayerId,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DeflectInfo {
    pub deflector: PlayerId,
    pub target: PlayerId,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Pending {
    pub stage: Stage,
    pub kind: PendingKind,
    /// Player making the original claim/action (Reactive tax / estate: the claimant).
    pub actor: PlayerId,
    /// Role claimed at `Stage::Action` (None = nothing to challenge).
    pub claim: Option<Role>,
    pub blockable: bool,
    pub block_roles: Vec<Role>,
    /// Players who said "no objection". Everyone alive except the current claimant
    /// must pass (or the timer must expire) for the window to close.
    pub passes: Vec<PlayerId>,
    pub block: Option<BlockInfo>,
    pub deflect: Option<DeflectInfo>,
    pub can_deflect: bool,
}

impl Pending {
    /// Who is currently making the claim others may challenge.
    pub fn claimant(&self) -> PlayerId {
        match self.stage {
            Stage::Block => self
                .block
                .as_ref()
                .map(|b| b.blocker.clone())
                .unwrap_or_else(|| self.actor.clone()),
            Stage::Deflect => self
                .deflect
                .as_ref()
                .map(|d| d.deflector.clone())
                .unwrap_or_else(|| self.actor.clone()),
            Stage::Action => self.actor.clone(),
        }
    }

    /// Can `player` open a block right now?
    /// Foreign Aid and Reactive Tax: anyone. Targeted actions: only the target.
    /// Untargeted claimed actions (e.g. Inquisitor exchange, Socialist share): anyone.
    pub fn may_block(&self, player: &str) -> bool {
        if self.stage != Stage::Action || !self.blockable || player == self.actor {
            return false;
        }
        match &self.kind {
            PendingKind::Action { action, target, .. } => {
                *action == Action::ForeignAid
                    || target.is_none()
                    || target.as_deref() == Some(player)
            }
            PendingKind::ReactiveTax { .. } => true,
            PendingKind::EstateClaim { .. } => false,
        }
    }
}

/// What happens after a card-loss (or other interrupt) finishes resolving.
/// This is the original's `next: {type: ...}` continuation, made explicit and exhaustive.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum Next {
    NextTurn,
    ApplyAction {
        action: Action,
        target: Option<PlayerId>,
        tax_role: Option<Role>,
    },
    /// A claim was proven true: reopen the block window (challenge now closed).
    ResumeBlock { pending: Box<Pending> },
    AcceptDeflect {
        pending: Box<Pending>,
        already_proven: bool,
    },
    /// A block was proven true / went unchallenged.
    BlockStands { pending: Box<Pending> },
    /// `target` loses an influence, then the turn ends.
    ApplyLoss { target: PlayerId, reason: LossReason },
    ApplyReactiveTax {
        claimant: PlayerId,
        from: PlayerId,
        amount: u32,
        then: Box<Next>,
    },
    ApplyEstate {
        claimant: PlayerId,
        eliminated: PlayerId,
        coins: u32,
        then: Box<Next>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum LossReason {
    /// You challenged and the claimant had the card.
    LostChallenge,
    /// You were caught bluffing an action / deflection / claim.
    CaughtBluffing,
    /// You were caught bluffing a block.
    CaughtBluffingBlock,
    Assassinated,
    Couped,
    /// Lawyer inherits coins but pays with an influence.
    EstateInheritance,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingLoss {
    pub player: PlayerId,
    pub reason: LossReason,
    pub next: Next,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PoolCard {
    pub role: Role,
    /// `Some(i)` = currently in the player's hand at slot i; `None` = drawn from deck.
    pub hand_index: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingExchange {
    pub player: PlayerId,
    /// How many cards the player must keep (= number of live cards).
    pub keep: usize,
    pub pool: Vec<PoolCard>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingEstate {
    pub eliminated: PlayerId,
    pub coins: u32,
    pub passed: Vec<PlayerId>,
    pub then: Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum ReactiveEvent {
    Assassination,
    Coup,
    ContessaBlock,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingReactiveTax {
    pub event: ReactiveEvent,
    /// The player who will pay (the assassin / the player who couped / the blocked assassin).
    pub actor: PlayerId,
    pub amount: u32,
    pub responded: Vec<PlayerId>,
    /// First player to claim wins; the window then closes for everyone.
    pub claimed_by: Option<PlayerId>,
    pub then: Next,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingInspect {
    pub actor: PlayerId,
    pub target: PlayerId,
    /// Secret: only the actor may see this.
    pub revealed: Role,
    pub target_hand_index: usize,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum TempSource {
    Deck,
    Target { hand_index: usize },
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct JesterTemp {
    pub role: Role,
    pub source: TempSource,
}

/// Jester: one card drawn from the deck, one random live card of the target
/// (left in place until resolved; the original marked it "lost" mid-action which
/// could make the target look eliminated).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingJester {
    pub actor: PlayerId,
    pub target: PlayerId,
    /// Always exactly two: index 0 = deck card, index 1 = target's card.
    pub temps: Vec<JesterTemp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum SocialistStage {
    Opponents,
    Actor,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum SocialistGive {
    Coin,
    Card { hand_index: usize },
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct SocialistPick {
    pub player: PlayerId,
    pub give: SocialistGive,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum PoolOrigin {
    Own { hand_index: usize },
    Opponent { player: PlayerId, hand_index: usize },
}

/// Pool entries are addressed by opaque `id` so the actor can't tell who gave what
/// (the original leaked `fromPlayerId` in the shared state).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PoolEntry {
    pub id: u8,
    pub role: Role,
    pub origin: PoolOrigin,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct PendingSocialist {
    pub actor: PlayerId,
    pub stage: SocialistStage,
    pub opponents: Vec<PlayerId>,
    pub choices: Vec<SocialistPick>,
    /// Filled when `stage == Actor` and at least one card was given.
    pub pool: Vec<PoolEntry>,
    pub must_keep: usize,
}

// ─────────────────────────────────────────────────────────────
// Commands (client -> server)
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum Command {
    /// Turn player: choose an action. `target` for targeted actions;
    /// `tax_role` only for `TaxAssignment`.
    TakeAction {
        action: Action,
        #[cfg_attr(feature = "serde", serde(default))]
        target: Option<PlayerId>,
        #[cfg_attr(feature = "serde", serde(default))]
        tax_role: Option<Role>,
    },
    /// "Tkadheb!" — challenge the current claim (action stage or deflection).
    Challenge,
    /// Open a block with one of `Pending::block_roles`.
    Block { role: Role },
    /// Challenge the current block claim.
    ChallengeBlock,
    /// "No objection."
    Pass,
    /// Assassination target with Contessa + 2 coins: redirect to another player.
    Deflect { target: PlayerId },
    ChooseLoss { card_index: usize },
    /// Indices into `PendingExchange::pool`.
    ChooseExchange { pool_indices: Vec<usize> },
    /// Lawyer estate: `true` = claim it (as yourself), `false` = pass.
    EstateClaim { claim: bool },
    /// Customs Officer reaction: `true` = claim, `false` = pass.
    ReactiveTax { claim: bool },
    InspectDecision { force_swap: bool },
    JesterSwap {
        /// 0 = deck card, 1 = target's card.
        keep_temp: usize,
        replace_hand_index: usize,
    },
    SocialistGive { give: SocialistGive },
    /// Ids of `PendingSocialist::pool` entries to keep (exactly `must_keep`).
    SocialistKeep { pool_ids: Vec<u8> },
}

// ─────────────────────────────────────────────────────────────
// Events (server -> clients): drive animations, sounds and the localized log.
// All events are PUBLIC information.
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum Event {
    TurnStarted { player: PlayerId },
    ActionDeclared {
        actor: PlayerId,
        action: Action,
        target: Option<PlayerId>,
        claim: Option<Role>,
    },
    ActionResolved {
        actor: PlayerId,
        action: Action,
        target: Option<PlayerId>,
    },
    /// Target died / vanished mid-resolution, nothing happened.
    ActionFizzled { actor: PlayerId, action: Action },
    /// `from`/`to` = `None` means the bank.
    CoinsMoved {
        from: Option<PlayerId>,
        to: Option<PlayerId>,
        amount: u32,
    },
    CustomsTaxPaid {
        payer: PlayerId,
        officer: PlayerId,
        amount: u32,
    },
    TaxAssigned { officer: PlayerId, role: Role },
    Challenged {
        challenger: PlayerId,
        claimant: PlayerId,
        role: Role,
    },
    /// Claimant revealed the card: challenger must lose an influence.
    ChallengeFailed {
        challenger: PlayerId,
        claimant: PlayerId,
        role: Role,
    },
    /// Claimant was lying.
    BluffCaught {
        challenger: PlayerId,
        claimant: PlayerId,
        role: Role,
    },
    BlockDeclared { blocker: PlayerId, role: Role },
    BlockStands { blocker: PlayerId, role: Role },
    /// Block was a bluff; the blocked action continues.
    BlockBroken { blocker: PlayerId, role: Role },
    DeflectDeclared {
        deflector: PlayerId,
        new_target: PlayerId,
    },
    DeflectAccepted {
        deflector: PlayerId,
        new_target: PlayerId,
    },
    CardLost {
        player: PlayerId,
        role: Role,
        out: bool,
    },
    PlayerEliminated { player: PlayerId },
    CardsExchanged { player: PlayerId },
    InspectResolved {
        actor: PlayerId,
        target: PlayerId,
        swapped: bool,
    },
    JesterResolved { actor: PlayerId, target: PlayerId },
    SocialistResolved {
        actor: PlayerId,
        coins: u32,
        cards: u32,
    },
    EstateOpened { eliminated: PlayerId, coins: u32 },
    EstateClaimed {
        claimant: PlayerId,
        eliminated: PlayerId,
        coins: u32,
    },
    EstateUnclaimed { eliminated: PlayerId, coins: u32 },
    ReactiveTaxOpened {
        actor: PlayerId,
        event: ReactiveEvent,
        amount: u32,
    },
    ReactiveTaxClaimed {
        claimant: PlayerId,
        from: PlayerId,
        amount: u32,
    },
    ReactiveTaxCancelled { from: PlayerId },
    /// A phase timer expired and a default was applied.
    TimedOut { player: Option<PlayerId> },
    GameOver { winner: Option<PlayerId> },
}

// ─────────────────────────────────────────────────────────────
// Errors
// ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize),
    serde(tag = "code", rename_all = "camelCase", rename_all_fields = "camelCase")
)]
pub enum CoupError {
    UnknownPlayer,
    NotAlive,
    GameOver,
    /// `expected_phase` didn't match `GameState::phase_id`.
    StalePhase,
    WrongPhase,
    NotYourTurn,
    NotAllowed,
    AlreadyResponded,
    ActionUnavailable,
    MustCoup { threshold: u32 },
    NotEnoughCoins { needed: u32 },
    CannotAffordTax { needed: u32 },
    InvalidTarget,
    InvalidChoice,
    NothingToChallenge,
    InvalidConfig { reason: String },
}

impl std::fmt::Display for CoupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl std::error::Error for CoupError {}
