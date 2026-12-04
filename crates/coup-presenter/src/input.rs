//! Screen actions and per-prompt selection state.

use coup_core::{Action, PlayerId, Role};

/// Something the user did on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiAction {
    /// Pick an action from the action grid.
    ChooseAction(Action),
    /// Pick a target row by player id.
    PickPlayer(PlayerId),
    /// Pick a role row.
    PickRole(Role),
    /// Tap the n-th selectable card of the current sheet.
    ToggleCard(usize),
    /// Press the n-th button of the current sheet.
    Button(usize),
    /// Confirm the current selection.
    Confirm,
    /// Close the current selection sheet.
    Cancel,
}

/// Where the app should go after a Game Over button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// Start another game.
    NewGame,
    /// Return to Home.
    Home,
}

/// A selection sheet the presenter itself opens (no engine phase behind it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PendingChoice {
    /// Choose a target for this action.
    Target(Action),
    /// Choose the Customs Officer's taxed role.
    TaxRole,
    /// Choose a new target for an assassination.
    Deflect,
}

/// Everything the user has picked but not yet confirmed.
#[derive(Clone, Debug, Default)]
pub(crate) struct SelectionState {
    pub phase_id: Option<u64>,
    pub turn_player: Option<PlayerId>,
    pub pending: Option<PendingChoice>,
    pub target: Option<PlayerId>,
    pub role: Option<Role>,
    pub picked: Vec<usize>,
    pub step: usize,
    pub temp: Option<usize>,
}

impl SelectionState {
    /// Clears the selection whenever the decision window or the turn changes.
    pub fn synchronize(&mut self, phase_id: u64, turn_player: &str) {
        let phase_changed = self.phase_id != Some(phase_id);
        let turn_changed = self.turn_player.as_deref() != Some(turn_player);
        if phase_changed || turn_changed {
            self.clear();
            self.phase_id = Some(phase_id);
            self.turn_player = Some(turn_player.to_owned());
        }
    }

    /// Forgets every pick and closes any presenter-owned sheet.
    pub fn clear(&mut self) {
        self.pending = None;
        self.target = None;
        self.role = None;
        self.picked.clear();
        self.step = 0;
        self.temp = None;
    }

    /// Selects exactly one item.
    pub fn pick_one(&mut self, item: usize) {
        self.picked.clear();
        self.picked.push(item);
    }

    /// Toggles an item in a multi-pick selection limited to `limit` items.
    /// With a limit of one, a new item replaces the old one.
    pub fn toggle_limited(&mut self, item: usize, limit: usize) {
        if let Some(position) = self.picked.iter().position(|picked| *picked == item) {
            self.picked.remove(position);
        } else if limit <= 1 {
            self.pick_one(item);
        } else if self.picked.len() < limit {
            self.picked.push(item);
            self.picked.sort_unstable();
        }
    }
}
