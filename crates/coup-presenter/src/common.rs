//! Small helpers shared by the presenter modules.

use coup_core::{GameView, PlayerView};

/// Number of avatar hues the renderer cycles through.
pub(crate) const HUE_COUNT: usize = 5;

/// Display name of a player, falling back to the raw id.
pub(crate) fn player_name(view: &GameView, id: &str) -> String {
    view.players
        .iter()
        .find(|player| player.id.as_str() == id)
        .map_or_else(|| id.to_owned(), |player| player.name.clone())
}

/// Hue index of a player: seat position in `view.players` modulo the hue count.
pub(crate) fn hue_of(view: &GameView, id: &str) -> usize {
    view.players
        .iter()
        .position(|player| player.id.as_str() == id)
        .map_or(0, |index| index % HUE_COUNT)
}

/// Whether the game is currently waiting on this player.
pub(crate) fn is_waiting_on(view: &GameView, id: &str) -> bool {
    view.waiting_on.iter().any(|player| player.as_str() == id)
}

/// Whether the player is still in the game.
pub(crate) fn is_alive(view: &GameView, id: &str) -> bool {
    view.players
        .iter()
        .any(|player| player.id.as_str() == id && player.alive)
}

/// The viewer's own player entry.
pub(crate) fn me_view<'a>(view: &'a GameView, me: &str) -> Option<&'a PlayerView> {
    view.players.iter().find(|player| player.id.as_str() == me)
}

/// Every other player in turn order starting after `me`, with their seat index.
pub(crate) fn others_in_order<'a>(view: &'a GameView, me: &str) -> Vec<(usize, &'a PlayerView)> {
    let count = view.players.len();
    let Some(my_index) = view.players.iter().position(|player| player.id.as_str() == me) else {
        return view.players.iter().enumerate().collect();
    };
    (1..count)
        .map(|offset| {
            let index = (my_index + offset) % count;
            (index, &view.players[index])
        })
        .collect()
}
