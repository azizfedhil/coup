//! Host-authoritative room state, command validation, timers, and bot scheduling.

use std::collections::{HashMap, HashSet, VecDeque};

use coup_core::{bot, Event, GameState, PlayerId};

use crate::{
    ids::clean_name,
    lobby::{plan_seating, LobbySeat, LobbyView, RoomSettings, StartError},
    protocol::{
        ClientBody, ClientPacket, CloseReason, CommandOutcome, HostBody, JoinReject,
        NumberedEvent, RejectCode, Snapshot,
    },
    rng::HostRng,
    DISCONNECT_GRACE_MS, EVENT_WINDOW, LOBBY_DISCONNECT_REMOVE_MS, PROTOCOL_VERSION,
};

/// Error returned by a host-only room control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostError {
    /// The control is not valid in the room's current state.
    WrongState,
    /// The requested player identity is not a current room member.
    UnknownPlayer,
    /// The host cannot kick their own seat.
    CannotKickHost,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongState => formatter.write_str("control is not valid in this room state"),
            Self::UnknownPlayer => formatter.write_str("unknown player"),
            Self::CannotKickHost => formatter.write_str("the host cannot kick their own seat"),
        }
    }
}

impl std::error::Error for HostError {}

/// One host response queued for delivery to a particular player.
#[derive(Clone, Debug)]
pub struct Outbound {
    /// Player identity that should receive this body.
    pub to: PlayerId,
    /// Versioned host message body for the transport to wrap and deliver.
    pub body: HostBody,
}

#[derive(Clone)]
struct Member {
    player_id: PlayerId,
    token: String,
    name: String,
    connected: bool,
    disconnected_at_ms: Option<u64>,
    left: bool,
    last_cmd: Option<(u64, CommandOutcome)>,
}

struct Run {
    state: GameState,
    events: VecDeque<NumberedEvent>,
    bot_due: HashMap<PlayerId, (u64, u64)>,
    bot_skipped: HashSet<(PlayerId, u64)>,
}

/// Owns one room's identity, members, lobby, game, timers, and output queue.
///
/// No method performs IO or reads a clock. Callers pass session-relative `now_ms`
/// values and deliver the returned outbox messages through their chosen transport.
pub struct HostSession {
    code: String,
    host: PlayerId,
    settings: RoomSettings,
    members: Vec<Member>,
    kicked: Vec<PlayerId>,
    run: Option<Run>,
    next_seq: u64,
    next_event_no: u64,
    closed: Option<CloseReason>,
    rng: HostRng,
    outbox: Vec<Outbound>,
    bot_driven_cache: HashSet<PlayerId>,
}

impl HostSession {
    /// Creates a room and queues its initial Welcome and Lobby messages for the host.
    pub fn create(
        code: String,
        host_id: PlayerId,
        host_token: String,
        host_name: String,
    ) -> Result<Self, JoinReject> {
        let name = clean_name(&host_name).ok_or(JoinReject::BadName)?;
        if host_token.is_empty() {
            return Err(JoinReject::BadToken);
        }
        let mut session = Self {
            code,
            host: host_id.clone(),
            settings: RoomSettings::default(),
            members: vec![Member {
                player_id: host_id.clone(),
                token: host_token,
                name,
                connected: true,
                disconnected_at_ms: None,
                left: false,
                last_cmd: None,
            }],
            kicked: Vec::new(),
            run: None,
            next_seq: 1,
            next_event_no: 1,
            closed: None,
            rng: HostRng::new(),
            outbox: Vec::new(),
            bot_driven_cache: HashSet::new(),
        };
        session.queue(host_id.clone(), HostBody::Welcome { you: host_id });
        session.broadcast_lobby();
        Ok(session)
    }

    /// Handles one authenticated or unauthenticated client packet.
    pub fn handle_packet(&mut self, packet: ClientPacket, now_ms: u64) {
        if self.closed.is_some() {
            return;
        }

        let ClientPacket { v, player_id, token, body } = packet;
        if v != PROTOCOL_VERSION {
            if matches!(&body, ClientBody::Join { .. }) {
                self.queue(
                    player_id,
                    HostBody::JoinRejected { reason: JoinReject::BadVersion },
                );
            }
            return;
        }

        if let ClientBody::Join { name } = body {
            self.handle_join(player_id, token, name, now_ms);
            return;
        }

        let Some(member_index) = self.members.iter().position(|member| member.player_id == player_id)
        else {
            return;
        };
        if self.members[member_index].token != token {
            return;
        }

        match body {
            ClientBody::Hello { last_seq: _ } => self.handle_hello(member_index, now_ms),
            ClientBody::Leave => self.handle_leave(member_index, now_ms),
            ClientBody::Command { cmd_id, phase_id, cmd } => {
                self.handle_command(member_index, cmd_id, phase_id, cmd, now_ms)
            }
            ClientBody::Join { .. } => {}
        }
    }

    /// Applies transport presence for a member and queues refreshed public state.
    pub fn set_connected(&mut self, player: &str, connected: bool, now_ms: u64) {
        if self.closed.is_some() {
            return;
        }
        let changed = self.update_connected(player, connected, now_ms);
        if !changed {
            return;
        }
        if self.run.is_some() {
            self.refresh_game(now_ms);
        } else {
            self.broadcast_lobby();
        }
    }

    /// Advances game timers, disconnection grace periods, bot turns, and lobby cleanup.
    pub fn poll(&mut self, now_ms: u64) {
        if self.closed.is_some() {
            return;
        }

        if self.run.is_none() {
            let before = self.members.len();
            self.members.retain(|member| {
                member.player_id == self.host
                    || member.left
                    || member.connected
                    || member.disconnected_at_ms.is_none_or(|at| {
                        now_ms.saturating_sub(at) < LOBBY_DISCONNECT_REMOVE_MS
                    })
            });
            if self.members.len() != before {
                self.broadcast_lobby();
            }
            return;
        }

        let tick_events = if let Some(run) = self.run.as_mut() {
            run.state.tick(now_ms, &mut self.rng)
        } else {
            Vec::new()
        };
        if !tick_events.is_empty() {
            self.after_change(tick_events, now_ms);
        } else {
            let bot_set_changed = self.sync_bot_driven(now_ms);
            self.schedule_bots(now_ms);
            if bot_set_changed {
                self.queue_snapshots(now_ms);
            }
        }

        let mut due: Vec<(PlayerId, u64, u64)> = self
            .run
            .as_ref()
            .map(|run| {
                run.bot_due
                    .iter()
                    .filter(|(_, (_, due_ms))| *due_ms <= now_ms)
                    .map(|(id, (phase_id, due_ms))| (id.clone(), *phase_id, *due_ms))
                    .collect()
            })
            .unwrap_or_default();
        due.sort_by(|left, right| left.2.cmp(&right.2).then_with(|| left.0.cmp(&right.0)));

        for (player, phase_id, _) in due {
            let current_phase = self.run.as_ref().map(|run| run.state.phase_id);
            if current_phase != Some(phase_id) {
                if let Some(run) = self.run.as_mut() {
                    run.bot_due.remove(&player);
                }
                continue;
            }
            if let Some(run) = self.run.as_mut() {
                run.bot_due.remove(&player);
            }

            let result = if let Some(run) = self.run.as_mut() {
                match bot::decide(&run.state, &player, &mut self.rng) {
                    Some(command) => Some(run.state.apply(
                        &player,
                        command,
                        Some(phase_id),
                        now_ms,
                        &mut self.rng,
                    )),
                    None => None,
                }
            } else {
                None
            };
            match result {
                Some(Ok(events)) => self.after_change(events, now_ms),
                Some(Err(_)) | None => {
                    if let Some(run) = self.run.as_mut() {
                        run.bot_skipped.insert((player, phase_id));
                    }
                }
            }
        }
    }

    /// Returns the earliest absolute session-relative time that may need polling.
    pub fn next_wakeup_ms(&self) -> Option<u64> {
        if self.closed.is_some() {
            return None;
        }
        let mut earliest = None;
        let mut include = |time: u64| {
            earliest = Some(earliest.map_or(time, |old: u64| old.min(time)));
        };

        if let Some(run) = &self.run {
            if let Some(deadline) = run.state.deadline_ms {
                include(deadline);
            }
            for (_, due_ms) in run.bot_due.values() {
                include(*due_ms);
            }
            for member in self.members.iter().filter(|member| {
                !member.connected
                    && !member.left
                    && !self.bot_driven_cache.contains(&member.player_id)
            }) {
                if let Some(disconnected_at) = member.disconnected_at_ms {
                    include(disconnected_at.saturating_add(DISCONNECT_GRACE_MS));
                }
            }
        } else {
            for member in self
                .members
                .iter()
                .filter(|member| member.player_id != self.host && !member.connected && !member.left)
            {
                if let Some(disconnected_at) = member.disconnected_at_ms {
                    include(disconnected_at.saturating_add(LOBBY_DISCONNECT_REMOVE_MS));
                }
            }
        }
        earliest
    }

    /// Updates host-owned lobby settings and broadcasts the resulting view.
    pub fn set_settings(&mut self, settings: RoomSettings) -> Result<(), HostError> {
        if self.closed.is_some() || self.run.is_some() {
            return Err(HostError::WrongState);
        }
        self.settings = settings.clamped();
        self.broadcast_lobby();
        Ok(())
    }

    /// Kicks a non-host member while the room is still in the lobby.
    pub fn kick(&mut self, player: &str) -> Result<(), HostError> {
        if self.closed.is_some() || self.run.is_some() {
            return Err(HostError::WrongState);
        }
        if player == self.host {
            return Err(HostError::CannotKickHost);
        }
        let Some(index) = self.members.iter().position(|member| member.player_id == player) else {
            return Err(HostError::UnknownPlayer);
        };
        let removed = self.members.remove(index);
        self.kicked.push(removed.player_id.clone());
        self.queue(removed.player_id, HostBody::Kicked);
        self.broadcast_lobby();
        Ok(())
    }

    /// Starts a game from the current human roster and broadcasts its first snapshot.
    pub fn start(&mut self, now_ms: u64) -> Result<(), StartError> {
        if self.closed.is_some() || self.run.is_some() {
            return Err(StartError::NotInLobby);
        }
        let humans: Vec<(PlayerId, String)> = self
            .members
            .iter()
            .filter(|member| !member.left)
            .map(|member| (member.player_id.clone(), member.name.clone()))
            .collect();
        let players = plan_seating(&humans, &self.settings, &mut self.rng)?;
        self.rng.reseed();
        let state = GameState::new(players, self.settings.to_config(), now_ms, &mut self.rng)
            .map_err(|error| StartError::Engine(error.to_string()))?;
        self.run = Some(Run {
            state,
            events: VecDeque::new(),
            bot_due: HashMap::new(),
            bot_skipped: HashSet::new(),
        });
        self.after_change(Vec::new(), now_ms);
        Ok(())
    }

    /// Returns a finished game to the lobby and removes members that permanently left.
    pub fn return_to_lobby(&mut self) -> Result<(), HostError> {
        if !self.game_over() {
            return Err(HostError::WrongState);
        }
        self.run = None;
        self.members.retain(|member| !member.left);
        for member in &mut self.members {
            member.last_cmd = None;
        }
        self.bot_driven_cache.clear();
        self.broadcast_lobby();
        Ok(())
    }

    /// Closes the room and queues a close notice for each member.
    pub fn close(&mut self, reason: CloseReason) {
        if self.closed.is_some() {
            return;
        }
        self.closed = Some(reason);
        for member in &self.members {
            self.outbox.push(Outbound {
                to: member.player_id.clone(),
                body: HostBody::RoomClosed { reason },
            });
        }
    }

    /// Drains queued host output in the order it was produced.
    pub fn drain_outbox(&mut self) -> Vec<Outbound> {
        std::mem::take(&mut self.outbox)
    }

    /// Returns a current public lobby view without queuing a message.
    pub fn lobby_view(&self) -> LobbyView {
        self.make_lobby_view(self.next_seq.saturating_sub(1))
    }

    /// Returns the room's close reason, if the host has closed it.
    pub fn closed(&self) -> Option<CloseReason> {
        self.closed
    }

    /// Returns the room code used for joining and display.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Reports whether the current game has reached its terminal phase.
    pub fn game_over(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.state.is_over())
    }

    fn handle_join(&mut self, player_id: PlayerId, token: String, requested_name: String, now_ms: u64) {
        if let Some(index) = self.members.iter().position(|member| member.player_id == player_id) {
            if self.members[index].token != token {
                self.queue(player_id, HostBody::JoinRejected { reason: JoinReject::BadToken });
                return;
            }
            let changed = self.update_connected(&player_id, true, now_ms);
            self.queue(player_id.clone(), HostBody::Welcome { you: player_id.clone() });
            if self.run.is_some() {
                if changed {
                    self.refresh_game(now_ms);
                } else {
                    self.queue_snapshot_to(&player_id, now_ms);
                }
            } else if changed {
                self.broadcast_lobby();
            } else {
                self.send_lobby_to(&player_id);
            }
            return;
        }

        if self.kicked.iter().any(|kicked| kicked == &player_id) {
            self.queue(player_id, HostBody::JoinRejected { reason: JoinReject::Kicked });
            return;
        }
        let Some(name) = clean_name(&requested_name) else {
            self.queue(player_id, HostBody::JoinRejected { reason: JoinReject::BadName });
            return;
        };
        if self.run.is_some() {
            self.queue(player_id, HostBody::JoinRejected { reason: JoinReject::GameStarted });
            return;
        }
        if self.members.iter().filter(|member| !member.left).count()
            >= coup_core::rules::MAX_PLAYERS
        {
            self.queue(player_id, HostBody::JoinRejected { reason: JoinReject::RoomFull });
            return;
        }

        let Some(name) = self.unique_name(name) else {
            self.queue(player_id, HostBody::JoinRejected { reason: JoinReject::BadName });
            return;
        };
        self.members.push(Member {
            player_id: player_id.clone(),
            token,
            name,
            connected: true,
            disconnected_at_ms: None,
            left: false,
            last_cmd: None,
        });
        self.queue(
            player_id.clone(),
            HostBody::Welcome { you: player_id },
        );
        self.broadcast_lobby();
    }

    fn handle_hello(&mut self, member_index: usize, now_ms: u64) {
        let player_id = self.members[member_index].player_id.clone();
        let changed = self.update_connected(&player_id, true, now_ms);
        if self.run.is_some() {
            if changed {
                self.refresh_game(now_ms);
            } else {
                self.queue_snapshot_to(&player_id, now_ms);
            }
        } else if changed {
            self.broadcast_lobby();
        } else {
            self.send_lobby_to(&player_id);
        }
    }

    fn handle_leave(&mut self, member_index: usize, now_ms: u64) {
        let player = self.members[member_index].player_id.clone();
        if player == self.host {
            return;
        }
        if self.run.is_none() {
            self.members.remove(member_index);
            self.broadcast_lobby();
        } else {
            self.members[member_index].left = true;
            self.after_change(Vec::new(), now_ms);
        }
    }

    fn handle_command(
        &mut self,
        member_index: usize,
        cmd_id: u64,
        phase_id: Option<u64>,
        command: coup_core::Command,
        now_ms: u64,
    ) {
        let player = self.members[member_index].player_id.clone();
        if self.run.is_none() {
            self.queue(
                player,
                HostBody::CommandResult {
                    cmd_id,
                    outcome: CommandOutcome::Rejected { code: RejectCode::NoGame },
                },
            );
            return;
        }

        if let Some((last_id, outcome)) = self.members[member_index].last_cmd.clone() {
            if cmd_id == last_id {
                self.queue(player, HostBody::CommandResult { cmd_id, outcome });
                return;
            }
            if cmd_id < last_id {
                return;
            }
        }

        let result = if let Some(run) = self.run.as_mut() {
            run.state.apply(&player, command, phase_id, now_ms, &mut self.rng)
        } else {
            return;
        };
        let outcome = match &result {
            Ok(_) => CommandOutcome::Ok,
            Err(error) => CommandOutcome::Rejected { code: RejectCode::from(error) },
        };
        self.members[member_index].last_cmd = Some((cmd_id, outcome.clone()));
        self.queue(player, HostBody::CommandResult { cmd_id, outcome });
        if let Ok(events) = result {
            self.after_change(events, now_ms);
        }
    }

    fn unique_name(&self, name: String) -> Option<String> {
        let collides = |candidate: &str| {
            self.members
                .iter()
                .filter(|member| !member.left)
                .any(|member| member.name.to_lowercase() == candidate.to_lowercase())
        };
        if !collides(&name) {
            return Some(name);
        }
        for suffix in 2u32.. {
            let candidate = format!("{name} ({suffix})");
            if candidate.chars().count() > crate::NAME_MAX_CHARS {
                return None;
            }
            if !collides(&candidate) {
                return Some(candidate);
            }
        }
        None
    }

    fn update_connected(&mut self, player: &str, connected: bool, now_ms: u64) -> bool {
        let Some(member) = self.members.iter_mut().find(|member| member.player_id == player) else {
            return false;
        };
        if connected {
            let changed = !member.connected || member.disconnected_at_ms.is_some();
            member.connected = true;
            member.disconnected_at_ms = None;
            changed
        } else if member.connected || member.disconnected_at_ms.is_none() {
            member.connected = false;
            member.disconnected_at_ms = Some(now_ms);
            true
        } else {
            false
        }
    }

    fn after_change(&mut self, events: Vec<Event>, now_ms: u64) {
        if let Some(run) = self.run.as_mut() {
            for event in events {
                let no = self.next_event_no;
                self.next_event_no = self.next_event_no.saturating_add(1);
                run.events.push_back(NumberedEvent { no, event });
            }
            while run.events.len() > EVENT_WINDOW {
                run.events.pop_front();
            }
        }
        self.sync_bot_driven(now_ms);
        self.schedule_bots(now_ms);
        self.queue_snapshots(now_ms);
    }

    fn refresh_game(&mut self, now_ms: u64) {
        self.sync_bot_driven(now_ms);
        self.schedule_bots(now_ms);
        self.queue_snapshots(now_ms);
    }

    fn sync_bot_driven(&mut self, now_ms: u64) -> bool {
        let current: HashSet<PlayerId> = self.bot_driven_ids(now_ms).into_iter().collect();
        if current == self.bot_driven_cache {
            return false;
        }
        self.bot_driven_cache = current;
        true
    }

    fn bot_driven_ids(&self, now_ms: u64) -> Vec<PlayerId> {
        self.members
            .iter()
            .filter(|member| {
                member.left
                    || (!member.connected
                        && member.disconnected_at_ms.is_some_and(|at| {
                            now_ms.saturating_sub(at) >= DISCONNECT_GRACE_MS
                        }))
            })
            .map(|member| member.player_id.clone())
            .collect()
    }

    fn schedule_bots(&mut self, now_ms: u64) {
        let driven: HashSet<PlayerId> = self.bot_driven_ids(now_ms).into_iter().collect();
        let Some(run) = self.run.as_mut() else {
            return;
        };
        if run.state.is_over() {
            run.bot_due.clear();
            return;
        }

        let phase_id = run.state.phase_id;
        let waiting = run.state.waiting_on();
        let waiting_set: HashSet<PlayerId> = waiting.iter().cloned().collect();
        run.bot_due
            .retain(|player, (scheduled_phase, _)| *scheduled_phase == phase_id && waiting_set.contains(player));
        run.bot_skipped
            .retain(|(player, skipped_phase)| *skipped_phase == phase_id && waiting_set.contains(player));

        let candidates: Vec<PlayerId> = waiting
            .into_iter()
            .filter(|player| {
                run.state.player(player).is_some_and(|seat| seat.is_bot) || driven.contains(player)
            })
            .filter(|player| !run.bot_due.contains_key(player))
            .filter(|player| !run.bot_skipped.contains(&(player.clone(), phase_id)))
            .collect();
        for player in candidates {
            let delay = bot::suggested_delay_ms(&mut self.rng, &run.state);
            run.bot_due.insert(player, (phase_id, now_ms.saturating_add(delay)));
        }
    }

    fn queue_snapshots(&mut self, now_ms: u64) {
        let seq = self.take_seq();
        let recipients: Vec<PlayerId> = self
            .members
            .iter()
            .filter(|member| member.connected)
            .map(|member| member.player_id.clone())
            .collect();
        for player in recipients {
            if let Some(snapshot) = self.make_snapshot(&player, seq, now_ms) {
                self.queue(player, HostBody::Snapshot { snapshot });
            }
        }
    }

    fn queue_snapshot_to(&mut self, player: &str, now_ms: u64) {
        let seq = self.take_seq();
        if let Some(snapshot) = self.make_snapshot(player, seq, now_ms) {
            self.queue(player.to_string(), HostBody::Snapshot { snapshot });
        }
    }

    fn make_snapshot(&self, player: &str, seq: u64, now_ms: u64) -> Option<Snapshot> {
        let run = self.run.as_ref()?;
        let mut view = run.state.view_for(Some(player));
        view.deadline_ms = None;
        Some(Snapshot {
            seq,
            view,
            remaining_ms: run.state.deadline_ms.map(|deadline| deadline.saturating_sub(now_ms)),
            events: run.events.iter().cloned().collect(),
            away: self
                .members
                .iter()
                .filter(|member| !member.connected)
                .map(|member| member.player_id.clone())
                .collect(),
            bot_driven: self.bot_driven_ids(now_ms),
        })
    }

    fn broadcast_lobby(&mut self) {
        let seq = self.take_seq();
        let lobby = self.make_lobby_view(seq);
        let recipients: Vec<PlayerId> = self
            .members
            .iter()
            .filter(|member| !member.left)
            .map(|member| member.player_id.clone())
            .collect();
        for player in recipients {
            self.queue(player, HostBody::Lobby { lobby: lobby.clone() });
        }
    }

    fn send_lobby_to(&mut self, player: &str) {
        let seq = self.take_seq();
        let lobby = self.make_lobby_view(seq);
        self.queue(player.to_string(), HostBody::Lobby { lobby });
    }

    fn make_lobby_view(&self, seq: u64) -> LobbyView {
        LobbyView {
            seq,
            code: self.code.clone(),
            host: self.host.clone(),
            seats: self
                .members
                .iter()
                .filter(|member| !member.left)
                .map(|member| LobbySeat {
                    player_id: member.player_id.clone(),
                    name: member.name.clone(),
                    is_host: member.player_id == self.host,
                    connected: member.connected,
                })
                .collect(),
            settings: self.settings.clone(),
            max_seats: coup_core::rules::MAX_PLAYERS as u8,
        }
    }

    fn take_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn queue(&mut self, to: PlayerId, body: HostBody) {
        self.outbox.push(Outbound { to, body });
    }
}
