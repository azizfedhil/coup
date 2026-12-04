//! Versioned JSON messages exchanged by room clients and the host.

use coup_core::{Command, CoupError, Event, GameView, PlayerId};
use serde::{de::DeserializeOwned, Deserialize, Serialize};


/// Authenticated client-to-host packet.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientPacket {
    /// Wire protocol version supported by the sender.
    pub v: u16,
    /// Player identity associated with this seat.
    pub player_id: PlayerId,
    /// Private seat token used to authenticate the player identity.
    pub token: String,
    /// Client action carried by this packet.
    pub body: ClientBody,
}

/// Client request body; host-only room controls are deliberately absent.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClientBody {
    /// Requests a seat or re-enters an existing seat with the same identity and token.
    Join {
        /// Display name requested for a new seat.
        name: String,
    },
    /// Requests the freshest room state after reconnecting.
    Hello {
        /// Highest room sequence previously applied by this client.
        last_seq: u64,
    },
    /// Leaves the room or permanently hands an in-game seat to a bot.
    Leave,
    /// Sends a game command with a retry-stable command ID.
    Command {
        /// Idempotency key for deduplication and retry.
        cmd_id: u64,
        /// Phase observed by the client, if any.
        phase_id: Option<u64>,
        /// Rules-engine command to apply.
        cmd: Command,
    },
}

/// Host-to-client packet; a network transport addresses it to its recipient.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostPacket {
    /// Wire protocol version supported by the host.
    pub v: u16,
    /// Host response carried by this packet.
    pub body: HostBody,
}

/// Host response body sent over an addressed transport.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum HostBody {
    /// Confirms the player identity assigned to the connected seat.
    Welcome {
        /// Player identity authenticated by the host.
        you: PlayerId,
    },
    /// Rejects a new or resumed seat request.
    JoinRejected {
        /// Reason the join was not accepted.
        reason: JoinReject,
    },
    /// Complete current lobby roster and settings.
    Lobby {
        /// Public lobby state with its room-wide sequence number.
        lobby: crate::LobbyView,
    },
    /// Complete player-redacted game state and recent events.
    Snapshot {
        /// Snapshot tailored to the addressed player.
        snapshot: Snapshot,
    },
    /// Result of a game command.
    CommandResult {
        /// Idempotency key of the command being answered.
        cmd_id: u64,
        /// Whether the host applied or rejected the command.
        outcome: CommandOutcome,
    },
    /// Informs a removed player that their seat was kicked.
    Kicked,
    /// Informs every room member that the host closed the room.
    RoomClosed {
        /// Reason recorded when the room was closed.
        reason: CloseReason,
    },
}

/// Reason a seat request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum JoinReject {
    /// Every seat is currently occupied.
    RoomFull,
    /// A new player tried to join after the game began.
    GameStarted,
    /// The packet used a different protocol version.
    BadVersion,
    /// The requested name could not be accepted.
    BadName,
    /// The token did not match the stored token for this player identity.
    BadToken,
    /// The identity was previously kicked from this room.
    Kicked,
}

/// Reason a host closed the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CloseReason {
    /// The host explicitly ended the room.
    HostEnded,
    /// No players remain in the room.
    AllPlayersLeft,
}

/// Result returned for a command submitted to the host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CommandOutcome {
    /// The engine accepted the command.
    Ok,
    /// The engine or room state refused the command.
    Rejected {
        /// Stable protocol classification for the refusal.
        code: RejectCode,
    },
}

/// Public, non-sensitive classification of a rejected game command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RejectCode {
    /// The client acted on a phase that has already changed.
    Stale,
    /// It is not this player's turn or response window.
    NotYourTurn,
    /// This player cannot make the requested choice in the current state.
    NotAllowed,
    /// The request failed a game-rule validation.
    Invalid,
    /// The game has already ended.
    GameOver,
    /// No game has started in this room.
    NoGame,
    /// A local client command was sent without receiving a result.
    NoReply,
}

impl From<&CoupError> for RejectCode {
    fn from(error: &CoupError) -> Self {
        match error {
            CoupError::StalePhase => Self::Stale,
            CoupError::NotYourTurn => Self::NotYourTurn,
            CoupError::NotAllowed
            | CoupError::WrongPhase
            | CoupError::AlreadyResponded
            | CoupError::ActionUnavailable
            | CoupError::NotAlive
            | CoupError::UnknownPlayer => Self::NotAllowed,
            CoupError::GameOver => Self::GameOver,
            CoupError::MustCoup { .. }
            | CoupError::NotEnoughCoins { .. }
            | CoupError::CannotAffordTax { .. }
            | CoupError::InvalidTarget
            | CoupError::InvalidChoice
            | CoupError::NothingToChallenge
            | CoupError::InvalidConfig { .. } => Self::Invalid,
        }
    }
}

/// One engine event assigned a room-lifetime event number.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberedEvent {
    /// Monotonically increasing room-lifetime event number.
    pub no: u64,
    /// Public rules-engine event.
    pub event: Event,
}

/// Complete, per-player game state sent after changes and during resynchronization.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Room-wide sequence number for this complete snapshot.
    pub seq: u64,
    /// Redacted game state for the addressed player; its deadline is always cleared.
    pub view: GameView,
    /// Remaining host-relative time for the current engine phase.
    pub remaining_ms: Option<u64>,
    /// Most recent events, oldest first, limited to [`EVENT_WINDOW`].
    pub events: Vec<NumberedEvent>,
    /// Human players whose transport connection is currently absent.
    pub away: Vec<PlayerId>,
    /// Human seats currently controlled by the host's bot scheduler.
    pub bot_driven: Vec<PlayerId>,
}

/// Encodes a serializable protocol value as compact JSON.
pub fn encode<T: Serialize>(value: &T) -> Result<String, NetError> {
    serde_json::to_string(value).map_err(|error| NetError::Json(error.to_string()))
}

/// Decodes a protocol value from JSON.
pub fn decode<T: DeserializeOwned>(text: &str) -> Result<T, NetError> {
    serde_json::from_str(text).map_err(|error| NetError::Json(error.to_string()))
}

/// JSON codec failure returned by [`encode`] and [`decode`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    /// JSON could not be encoded or decoded; the contained text is diagnostic only.
    Json(String),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(message) => write!(formatter, "JSON protocol error: {message}"),
        }
    }
}

impl std::error::Error for NetError {}

