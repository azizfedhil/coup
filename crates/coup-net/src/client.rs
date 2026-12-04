//! Client-side view, reconnect messages, and retry-safe game commands.

use std::collections::VecDeque;

use coup_core::{Command, PlayerId};

use crate::{
    lobby::LobbyView,
    protocol::{
        ClientBody, ClientPacket, CloseReason, CommandOutcome, HostBody, JoinReject, NumberedEvent,
        RejectCode, Snapshot,
    },
    CLIENT_MAX_TRIES, CLIENT_RESEND_MS, CLIENT_SILENCE_HELLO_MS, JOIN_TIMEOUT_MS,
    PROTOCOL_VERSION,
};

/// High-level connection state exposed to the UI or network driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conn {
    /// The client has sent or is about to send its Join request.
    Joining,
    /// The latest accepted room state is a lobby view.
    InLobby,
    /// The latest accepted room state is a game snapshot.
    InGame,
    /// The host or player has permanently closed this client session.
    Closed(ClosedWhy),
}

/// Reason a client session entered the closed state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClosedWhy {
    /// The local player explicitly left the room.
    Left,
    /// The host removed this player from the room.
    Kicked,
    /// The host closed the room.
    RoomClosed(CloseReason),
    /// The host rejected the Join request.
    JoinRejected(JoinReject),
    /// No host response arrived before the join timeout.
    HostUnreachable,
}

/// Latest client-visible state and command status.
#[derive(Clone, Debug)]
pub struct ClientState {
    /// Current connection and game-flow state.
    pub conn: Conn,
    /// Latest accepted lobby view, if the player is in the lobby.
    pub lobby: Option<LobbyView>,
    /// Latest player-redacted game snapshot, if a game is running.
    pub snapshot: Option<Snapshot>,
    /// Session-relative time at which the current snapshot was received.
    pub snapshot_received_ms: u64,
    /// Most recent command rejection or local no-reply timeout.
    pub last_reject: Option<RejectCode>,
    /// Whether a command is currently waiting for a result or phase change.
    pub command_in_flight: bool,
}

impl ClientState {
    /// Returns the snapshot timer reduced by time elapsed since the snapshot arrived.
    pub fn remaining_ms(&self, now_ms: u64) -> Option<u64> {
        self.snapshot.as_ref().and_then(|snapshot| {
            snapshot.remaining_ms.map(|remaining| {
                remaining.saturating_sub(now_ms.saturating_sub(self.snapshot_received_ms))
            })
        })
    }
}

#[derive(Clone)]
struct InFlight {
    packet: ClientPacket,
    cmd_id: u64,
    phase_id: u64,
    sent_at_ms: u64,
    tries: u32,
}

/// Stateful client endpoint for the host's versioned room protocol.
#[derive(Clone)]
pub struct ClientSession {
    me: PlayerId,
    token: String,
    name: String,
    state: ClientState,
    next_cmd_id: u64,
    in_flight: Option<InFlight>,
    latest_seq: u64,
    event_cursor: u64,
    has_seen_snapshot: bool,
    new_events: VecDeque<NumberedEvent>,
    last_heard_ms: Option<u64>,
    last_hello_ms: Option<u64>,
    last_join_sent_ms: u64,
    joined_at_ms: u64,
}

impl ClientSession {
    /// Creates a client session in Joining state using a local identity and token.
    pub fn new(player_id: PlayerId, token: String, name: String, now_ms: u64) -> Self {
        Self {
            me: player_id,
            token,
            name,
            state: ClientState {
                conn: Conn::Joining,
                lobby: None,
                snapshot: None,
                snapshot_received_ms: now_ms,
                last_reject: None,
                command_in_flight: false,
            },
            next_cmd_id: 1,
            in_flight: None,
            latest_seq: 0,
            event_cursor: 0,
            has_seen_snapshot: false,
            new_events: VecDeque::new(),
            last_heard_ms: None,
            last_hello_ms: None,
            last_join_sent_ms: now_ms,
            joined_at_ms: now_ms,
        }
    }

    /// Builds the initial or repeated Join packet for this identity and name.
    pub fn join_packet(&self) -> ClientPacket {
        self.packet(ClientBody::Join { name: self.name.clone() })
    }

    /// Builds a Leave packet and immediately closes the local session as Left.
    pub fn leave(&mut self) -> ClientPacket {
        let packet = self.packet(ClientBody::Leave);
        self.in_flight = None;
        self.state.command_in_flight = false;
        self.state.conn = Conn::Closed(ClosedWhy::Left);
        packet
    }

    /// Applies a host body, ignoring lobby or snapshot messages older than the latest sequence.
    pub fn on_host(&mut self, body: HostBody, now_ms: u64) {
        if matches!(self.state.conn, Conn::Closed(_)) {
            return;
        }
        self.last_heard_ms = Some(now_ms);
        match body {
            HostBody::Welcome { .. } => {}
            HostBody::JoinRejected { reason } => {
                self.close(ClosedWhy::JoinRejected(reason));
            }
            HostBody::Lobby { lobby } => {
                if lobby.seq <= self.latest_seq {
                    return;
                }
                self.latest_seq = lobby.seq;
                self.state.conn = Conn::InLobby;
                self.state.lobby = Some(lobby);
                self.state.snapshot = None;
                self.clear_in_flight();
            }
            HostBody::Snapshot { snapshot } => {
                if snapshot.seq <= self.latest_seq {
                    return;
                }
                self.latest_seq = snapshot.seq;
                self.apply_snapshot(snapshot, now_ms);
            }
            HostBody::CommandResult { cmd_id, outcome } => {
                if self.in_flight.as_ref().is_some_and(|in_flight| in_flight.cmd_id == cmd_id) {
                    self.clear_in_flight();
                    if let CommandOutcome::Rejected { code } = outcome {
                        self.state.last_reject = Some(code);
                    }
                }
            }
            HostBody::Kicked => self.close(ClosedWhy::Kicked),
            HostBody::RoomClosed { reason } => self.close(ClosedWhy::RoomClosed(reason)),
        }
    }

    /// Starts one game command if a game snapshot is current and no command is in flight.
    pub fn send(&mut self, command: Command, now_ms: u64) -> Option<ClientPacket> {
        if self.state.conn != Conn::InGame || self.in_flight.is_some() {
            return None;
        }
        let phase_id = self.state.snapshot.as_ref()?.view.phase_id;
        let cmd_id = self.next_cmd_id;
        self.next_cmd_id = self.next_cmd_id.saturating_add(1);
        let packet = self.packet(ClientBody::Command {
            cmd_id,
            phase_id: Some(phase_id),
            cmd: command,
        });
        self.state.last_reject = None;
        self.state.command_in_flight = true;
        self.in_flight = Some(InFlight {
            packet: packet.clone(),
            cmd_id,
            phase_id,
            sent_at_ms: now_ms,
            tries: 1,
        });
        Some(packet)
    }

    /// Produces due command retries, join retries, or active-session hello packets.
    pub fn poll(&mut self, now_ms: u64) -> Vec<ClientPacket> {
        if matches!(self.state.conn, Conn::Closed(_)) {
            return Vec::new();
        }

        if self.state.conn == Conn::Joining && self.last_heard_ms.is_none() {
            if now_ms.saturating_sub(self.joined_at_ms) >= JOIN_TIMEOUT_MS {
                self.close(ClosedWhy::HostUnreachable);
                return Vec::new();
            }
            if now_ms.saturating_sub(self.last_join_sent_ms) >= CLIENT_RESEND_MS {
                self.last_join_sent_ms = now_ms;
                return vec![self.join_packet()];
            }
            return Vec::new();
        }

        let mut packets = Vec::new();
        let retry_due = self
            .in_flight
            .as_ref()
            .is_some_and(|flight| now_ms.saturating_sub(flight.sent_at_ms) >= CLIENT_RESEND_MS);
        if retry_due {
            if let Some(flight) = self.in_flight.as_mut() {
                if flight.tries >= CLIENT_MAX_TRIES {
                    self.in_flight = None;
                    self.state.command_in_flight = false;
                    self.state.last_reject = Some(RejectCode::NoReply);
                } else {
                    flight.tries += 1;
                    flight.sent_at_ms = now_ms;
                    packets.push(flight.packet.clone());
                }
            }
        }

        if matches!(self.state.conn, Conn::InLobby | Conn::InGame) {
            let silence_base = self.last_heard_ms.unwrap_or(self.joined_at_ms);
            let hello_due = now_ms.saturating_sub(silence_base) >= CLIENT_SILENCE_HELLO_MS
                && self.last_hello_ms.is_none_or(|sent| {
                    now_ms.saturating_sub(sent) >= CLIENT_SILENCE_HELLO_MS
                });
            if hello_due {
                self.last_hello_ms = Some(now_ms);
                packets.push(self.packet(ClientBody::Hello { last_seq: self.latest_seq }));
            }
        }
        packets
    }

    /// Borrows the latest public client state.
    pub fn state(&self) -> &ClientState {
        &self.state
    }

    /// Drains newly observed engine events in ascending event-number order.
    pub fn take_events(&mut self) -> Vec<NumberedEvent> {
        self.new_events.drain(..).collect()
    }

    /// Takes and clears the latest command rejection or no-reply code, if one is set.
    pub fn take_reject(&mut self) -> Option<RejectCode> {
        self.state.last_reject.take()
    }

    /// Returns this endpoint's player identity.
    pub fn me(&self) -> &str {
        &self.me
    }

    pub(crate) fn next_wakeup_ms(&self) -> Option<u64> {
        if matches!(self.state.conn, Conn::Closed(_)) {
            return None;
        }
        let mut earliest = None;
        let mut include = |time: u64| {
            earliest = Some(earliest.map_or(time, |old: u64| old.min(time)));
        };

        if self.state.conn == Conn::Joining && self.last_heard_ms.is_none() {
            include(self.last_join_sent_ms.saturating_add(CLIENT_RESEND_MS));
            include(self.joined_at_ms.saturating_add(JOIN_TIMEOUT_MS));
        }
        if let Some(flight) = &self.in_flight {
            include(flight.sent_at_ms.saturating_add(CLIENT_RESEND_MS));
        }
        if matches!(self.state.conn, Conn::InLobby | Conn::InGame) {
            let silence_base = self.last_heard_ms.unwrap_or(self.joined_at_ms);
            let due = silence_base
                .saturating_add(CLIENT_SILENCE_HELLO_MS)
                .max(self.last_hello_ms.map_or(0, |sent| sent.saturating_add(CLIENT_SILENCE_HELLO_MS)));
            include(due);
        }
        earliest
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, now_ms: u64) {
        if self.has_seen_snapshot {
            for event in &snapshot.events {
                if event.no > self.event_cursor {
                    self.new_events.push_back(event.clone());
                    self.event_cursor = event.no;
                }
            }
        } else {
            self.event_cursor = snapshot.events.iter().map(|event| event.no).max().unwrap_or(0);
            self.has_seen_snapshot = true;
        }
        if self
            .in_flight
            .as_ref()
            .is_some_and(|in_flight| snapshot.view.phase_id != in_flight.phase_id)
        {
            self.clear_in_flight();
        }
        self.state.conn = Conn::InGame;
        self.state.lobby = None;
        self.state.snapshot_received_ms = now_ms;
        self.state.snapshot = Some(snapshot);
    }

    fn packet(&self, body: ClientBody) -> ClientPacket {
        ClientPacket {
            v: PROTOCOL_VERSION,
            player_id: self.me.clone(),
            token: self.token.clone(),
            body,
        }
    }

    fn clear_in_flight(&mut self) {
        self.in_flight = None;
        self.state.command_in_flight = false;
    }

    fn close(&mut self, reason: ClosedWhy) {
        self.clear_in_flight();
        self.state.conn = Conn::Closed(reason);
    }
}
