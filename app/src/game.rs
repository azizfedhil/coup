//! A local game: host room, its local client, the presenter and the polling task.
//!
//! Single-threaded by design: one GPUI timer task polls the room about every 100 ms on the UI
//! thread. Stage 3 will feed network messages into the same loop. Dropping a `GameSession`
//! drops the `Task`, which stops the timer.

use std::time::Duration;

use coup_net::{CloseReason, HostedRoom, MonoClock, RoomSettings};
use coup_presenter::{Presenter, TableVm, UiAction};
use gpui::{Context, Task};

use crate::Root;

const POLL_MS: u64 = 100;

pub struct GameSession {
    room: HostedRoom,
    clock: MonoClock,
    presenter: Presenter,
    pub name: String,
    timer: Task<()>,
    last_seq: Option<u64>,
}

impl GameSession {
    /// Standard-mode game against three bots.
    pub fn quick(name: &str) -> Result<Self, String> {
        let clock = MonoClock::new();
        let room = HostedRoom::quick_game(name, clock.now_ms()).map_err(|error| error.to_string())?;
        Ok(Self::new(room, clock, name))
    }

    /// Bot-filled game using the Lobby's settings.
    pub fn configured(name: &str, settings: RoomSettings) -> Result<Self, String> {
        let clock = MonoClock::new();
        let now_ms = clock.now_ms();
        let mut room = HostedRoom::create(name, now_ms).map_err(|error| format!("{error:?}"))?;
        room.set_settings(settings, now_ms).map_err(|error| error.to_string())?;
        room.start(now_ms).map_err(|error| error.to_string())?;
        Ok(Self::new(room, clock, name))
    }

    fn new(room: HostedRoom, clock: MonoClock, name: &str) -> Self {
        Self {
            room,
            clock,
            presenter: Presenter::new(),
            name: name.to_owned(),
            timer: Task::ready(()),
            last_seq: None,
        }
    }

    /// Starts the ~100 ms polling task; replacing `timer` cancels any previous one.
    pub fn start_polling(&mut self, cx: &mut Context<Root>) {
        self.timer = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(POLL_MS)).await;
                if this.update(cx, |root, cx| root.poll_game(cx)).is_err() {
                    break;
                }
            }
        });
    }

    /// One tick: advance host timers and bots, then hand new events and rejections to the presenter.
    pub fn poll(&mut self, cx: &mut Context<Root>) {
        let now_ms = self.clock.now_ms();
        self.room.poll(now_ms);
        // Local play has no remote players, so this is always empty; drain it anyway.
        let _ = self.room.take_remote_out();
        let events = self.room.take_events();
        let rejection = self.room.take_reject();
        let state = self.room.local_state();
        if let Some(snapshot) = state.snapshot.as_ref() {
            self.presenter.feed_events(events, &snapshot.view);
        }
        if let Some(code) = rejection {
            self.presenter.show_reject(code, now_ms);
        }
        let seq = state.snapshot.as_ref().map(|snapshot| snapshot.seq);
        let timer_running = state.remaining_ms(now_ms).is_some();
        let changed = seq != self.last_seq;
        self.last_seq = seq;
        if changed || timer_running {
            cx.notify();
        }
    }

    /// Turns a screen action into a command and sends it through the same path a guest would use.
    pub fn dispatch(&mut self, action: UiAction, cx: &mut Context<Root>) {
        let now_ms = self.clock.now_ms();
        if let Some(command) = self.presenter.ui(action, self.room.local_state()) {
            self.room.send(command, now_ms);
        }
        cx.notify();
    }

    /// The view-model for this frame.
    pub fn table_vm(&mut self) -> Option<TableVm> {
        let now_ms = self.clock.now_ms();
        self.presenter.present(self.room.local_state(), now_ms)
    }

    /// Where a Game Over button leads, if the action is one.
    pub fn nav(&self, action: &UiAction) -> Option<coup_presenter::Nav> {
        self.presenter.nav(action, self.room.local_state())
    }

    /// Ends the room; the caller then drops the session, which stops the timer.
    pub fn close(&mut self) {
        let now_ms = self.clock.now_ms();
        self.room.close(CloseReason::HostEnded, now_ms);
    }
}
