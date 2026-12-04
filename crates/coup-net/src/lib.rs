//! Sans-IO room protocol and host/client sessions for Coup.
//!
//! The host owns the rules engine and emits redacted [`Snapshot`] values. This crate
//! contains no socket, executor, or UI code; callers provide monotonic timestamps and
//! deliver the packets returned by the sessions.

#![deny(missing_docs)]

/// Client-side session state and retry handling.
pub mod client;
/// Monotonic clock helper for callers that need one.
pub mod clock;
/// Player identity, token, room-code, and display-name helpers.
pub mod ids;
/// Host-authoritative room state and game orchestration.
pub mod host;
/// In-process host and host-client routing glue.
pub mod hosted;
/// Lobby configuration, public lobby views, and game seating.
pub mod lobby;
/// JSON wire messages and codec errors.
pub mod protocol;
/// Host RNG seeded from process-local system entropy.
pub mod rng;

/// Version placed on every client and host packet.
pub const PROTOCOL_VERSION: u16 = 1;
/// Maximum number of Unicode scalar values in a cleaned player name.
pub const NAME_MAX_CHARS: usize = 20;
/// Number of seats a bot-filled quick game targets.
pub const BOT_FILL_TARGET: usize = 4;
/// Time before a disconnected in-game human seat is driven by a bot.
pub const DISCONNECT_GRACE_MS: u64 = 20_000;
/// Time before a disconnected lobby member is removed.
pub const LOBBY_DISCONNECT_REMOVE_MS: u64 = 30_000;
/// Maximum number of recent engine events included in a snapshot.
pub const EVENT_WINDOW: usize = 16;
/// Delay between client retries and join resends.
pub const CLIENT_RESEND_MS: u64 = 1_500;
/// Maximum number of sends for one client command, including the initial send.
pub const CLIENT_MAX_TRIES: u32 = 4;
/// Silence interval before an active client sends a resynchronization hello.
pub const CLIENT_SILENCE_HELLO_MS: u64 = 5_000;
/// Maximum time a client waits for a welcome or lobby after joining.
pub const JOIN_TIMEOUT_MS: u64 = 20_000;

/// Client session and state types re-exported at the crate root.
pub use client::{ClientSession, ClientState, ClosedWhy, Conn};
/// Monotonic clock type re-exported at the crate root.
pub use clock::MonoClock;
/// Host session and addressed host output types re-exported at the crate root.
pub use host::{HostError, HostSession, Outbound};
/// In-process host-room types re-exported at the crate root.
pub use hosted::{HostedError, HostedRoom, RemoteOut};
/// Lobby views, settings, seating, and start errors re-exported at the crate root.
pub use lobby::{plan_seating, LobbySeat, LobbyView, RoomSettings, StartError};
/// JSON packet, snapshot, error, and codec types re-exported at the crate root.
pub use protocol::{
    decode, encode, ClientBody, ClientPacket, CloseReason, CommandOutcome, HostBody, HostPacket,
    JoinReject, NetError, NumberedEvent, RejectCode, Snapshot,
};
/// Host entropy and RNG types re-exported at the crate root.
pub use rng::{entropy_u64, HostRng};
