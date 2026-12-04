//! In-process routing between a host session and the host's own client session.

use std::collections::VecDeque;

use coup_core::{Command, PlayerId};

use crate::{
    client::{ClientSession, ClientState},
    host::{HostError, HostSession},
    ids::{clean_name, new_player_id, new_room_code, new_token},
    lobby::{LobbyView, RoomSettings, StartError},
    protocol::{ClientPacket, CloseReason, HostBody, JoinReject, NumberedEvent},
    rng::HostRng,
};

/// Host message retained for a network driver to address and deliver.
#[derive(Clone, Debug)]
pub struct RemoteOut {
    /// Intended remote player identity.
    pub to: PlayerId,
    /// Host response body to wrap in a versioned packet.
    pub body: HostBody,
}

/// Error returned by the local hosted-room convenience operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostedError {
    /// Creating a host room or host identity failed.
    Join(JoinReject),
    /// The game could not be started from the current room state.
    Start(StartError),
    /// A host-only room control was invalid.
    Host(HostError),
}

impl std::fmt::Display for HostedError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Join(error) => write!(formatter, "room creation failed: {error:?}"),
            Self::Start(error) => write!(formatter, "game start failed: {error}"),
            Self::Host(error) => write!(formatter, "host control failed: {error}"),
        }
    }
}

impl std::error::Error for HostedError {}

impl From<JoinReject> for HostedError {
    fn from(error: JoinReject) -> Self {
        Self::Join(error)
    }
}

impl From<StartError> for HostedError {
    fn from(error: StartError) -> Self {
        Self::Start(error)
    }
}

impl From<HostError> for HostedError {
    fn from(error: HostError) -> Self {
        Self::Host(error)
    }
}

/// Owns a room host and its host-player client, routing their packets in process.
pub struct HostedRoom {
    host: HostSession,
    local: ClientSession,
    local_to_host: VecDeque<ClientPacket>,
    remote_out: Vec<RemoteOut>,
}

impl HostedRoom {
    /// Creates a room with fresh local player, token, and six-character room code.
    pub fn create(host_name: &str, now_ms: u64) -> Result<Self, JoinReject> {
        let mut rng = HostRng::new();
        let code = new_room_code(&mut rng);
        Self::create_with(code, new_player_id(), new_token(), host_name, now_ms)
    }

    /// Creates a room with caller-supplied identity values, useful to a host driver.
    pub fn create_with(
        code: String,
        player_id: PlayerId,
        token: String,
        name: &str,
        now_ms: u64,
    ) -> Result<Self, JoinReject> {
        let name = clean_name(name).ok_or(JoinReject::BadName)?;
        let host = HostSession::create(code, player_id.clone(), token.clone(), name.clone())?;
        let local = ClientSession::new(player_id, token, name, now_ms);
        let mut room = Self {
            host,
            local,
            local_to_host: VecDeque::new(),
            remote_out: Vec::new(),
        };
        room.pump(now_ms);
        Ok(room)
    }

    /// Creates a standard-mode host game for the player plus three bots.
    pub fn quick_game(host_name: &str, now_ms: u64) -> Result<Self, HostedError> {
        let mut room = Self::create(host_name, now_ms)?;
        let defaults = RoomSettings::default();
        room.set_settings(
            RoomSettings { turn_minutes: defaults.turn_minutes, extended: false, fill_bots: true },
            now_ms,
        )?;
        room.start(now_ms)?;
        Ok(room)
    }

    /// Returns the host player's latest client-visible state.
    pub fn local_state(&self) -> &ClientState {
        self.local.state()
    }

    /// Takes and clears the host player's latest command rejection, if any.
    pub fn take_reject(&mut self) -> Option<crate::RejectCode> {
        self.local.take_reject()
    }

    /// Returns the current public lobby state without queueing a message.
    pub fn lobby_view(&self) -> LobbyView {
        self.host.lobby_view()
    }

    /// Sends a host-player game command through the same client protocol used by guests.
    pub fn send(&mut self, command: Command, now_ms: u64) {
        if let Some(packet) = self.local.send(command, now_ms) {
            self.local_to_host.push_back(packet);
        }
        self.pump(now_ms);
    }

    /// Handles one packet received from a remote player and pumps resulting output.
    pub fn handle_remote(&mut self, packet: ClientPacket, now_ms: u64) {
        self.host.handle_packet(packet, now_ms);
        self.pump(now_ms);
    }

    /// Applies transport presence for a room member and pumps updated state.
    pub fn set_connected(&mut self, player: &str, connected: bool, now_ms: u64) {
        self.host.set_connected(player, connected, now_ms);
        self.pump(now_ms);
    }

    /// Polls host timers and local-client retries, then routes all resulting packets.
    pub fn poll(&mut self, now_ms: u64) {
        self.host.poll(now_ms);
        self.local_to_host.extend(self.local.poll(now_ms));
        self.pump(now_ms);
    }

    /// Changes host-owned settings while in the lobby and routes the new Lobby message.
    pub fn set_settings(&mut self, settings: RoomSettings, now_ms: u64) -> Result<(), HostError> {
        self.host.set_settings(settings)?;
        self.pump(now_ms);
        Ok(())
    }

    /// Kicks a lobby member and routes the Kicked and Lobby messages.
    pub fn kick(&mut self, player: &str, now_ms: u64) -> Result<(), HostError> {
        self.host.kick(player)?;
        self.pump(now_ms);
        Ok(())
    }

    /// Starts the game and routes the host player's first snapshot.
    pub fn start(&mut self, now_ms: u64) -> Result<(), StartError> {
        self.host.start(now_ms)?;
        self.pump(now_ms);
        Ok(())
    }

    /// Returns a completed game to its lobby and routes the refreshed Lobby message.
    pub fn return_to_lobby(&mut self, now_ms: u64) -> Result<(), HostError> {
        self.host.return_to_lobby()?;
        self.pump(now_ms);
        Ok(())
    }

    /// Closes the room and routes the host player's close notice.
    pub fn close(&mut self, reason: CloseReason, now_ms: u64) {
        self.host.close(reason);
        self.pump(now_ms);
    }

    /// Drains output for remote players; local play normally leaves this empty.
    pub fn take_remote_out(&mut self) -> Vec<RemoteOut> {
        std::mem::take(&mut self.remote_out)
    }

    /// Drains newly received engine events for host-side animations or logging.
    pub fn take_events(&mut self) -> Vec<NumberedEvent> {
        self.local.take_events()
    }

    /// Returns the earliest scheduled host or local-client wake time.
    pub fn next_wakeup_ms(&self) -> Option<u64> {
        match (self.host.next_wakeup_ms(), self.local.next_wakeup_ms()) {
            (Some(host), Some(client)) => Some(host.min(client)),
            (Some(host), None) => Some(host),
            (None, Some(client)) => Some(client),
            (None, None) => None,
        }
    }

    fn pump(&mut self, now_ms: u64) {
        for _ in 0..8 {
            let mut progressed = false;
            for output in self.host.drain_outbox() {
                progressed = true;
                if output.to == self.local.me() {
                    self.local.on_host(output.body, now_ms);
                } else {
                    self.remote_out.push(RemoteOut { to: output.to, body: output.body });
                }
            }
            while let Some(packet) = self.local_to_host.pop_front() {
                progressed = true;
                self.host.handle_packet(packet, now_ms);
            }
            if !progressed {
                break;
            }
        }
    }
}
