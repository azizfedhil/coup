//! One-line event strip sentences built from public engine events.

use coup_core::{Event, GameView};

use crate::{common::player_name, content, strings as s};

/// The sentence for an event, or `None` when it carries nothing worth a line.
pub(crate) fn event_line(event: &Event, view: &GameView) -> Option<String> {
    match event {
        Event::ActionDeclared { actor, action, target, claim } => {
            let who = player_name(view, actor);
            let mut line = match claim {
                Some(role) => s::fill(
                    s::CLAIM_EVENT,
                    &[("name", who), ("role", content::role_name(*role))],
                ),
                None => s::fill(
                    s::ACTION_EVENT,
                    &[("name", who), ("action", action_title(*action, view))],
                ),
            };
            if let Some(target) = target {
                line.push_str(" — ");
                line.push_str(&player_name(view, target));
            }
            Some(line)
        }
        Event::Challenged { challenger, .. } => Some(s::fill(
            s::CHALLENGED_EVENT,
            &[("name", player_name(view, challenger))],
        )),
        Event::ChallengeFailed { challenger, role, .. } => Some(s::fill(
            s::CHALLENGE_FAILED_EVENT,
            &[
                ("role", content::role_name(*role)),
                ("name", player_name(view, challenger)),
            ],
        )),
        Event::BluffCaught { claimant, .. } => Some(s::fill(
            s::BLUFF_EVENT,
            &[("name", player_name(view, claimant))],
        )),
        Event::BlockDeclared { blocker, role } => Some(s::fill(
            s::BLOCK_EVENT,
            &[
                ("role", content::role_name(*role)),
                ("name", player_name(view, blocker)),
            ],
        )),
        Event::CardLost { player, role, .. } => Some(s::fill(
            s::CARD_LOST_EVENT,
            &[
                ("name", player_name(view, player)),
                ("role", content::role_name(*role)),
            ],
        )),
        Event::PlayerEliminated { player } => Some(s::fill(
            s::OUT_EVENT,
            &[("name", player_name(view, player))],
        )),
        Event::TimedOut { .. } => Some(s::TIMEOUT_LINE.to_owned()),
        Event::GameOver { winner } => winner
            .as_deref()
            .map(|winner| s::fill(s::WIN_EVENT, &[("name", player_name(view, winner))])),
        Event::TurnStarted { player } => Some(s::fill(
            s::TURN_EVENT,
            &[("name", player_name(view, player))],
        )),
        _ => None,
    }
}

/// Whether the event is only the generic "whose turn" line.
pub(crate) fn is_turn_marker(event: &Event) -> bool {
    matches!(event, Event::TurnStarted { .. })
}

/// Action title, with the live thresholds for Assassinate and Coup.
pub(crate) fn action_title(action: coup_core::Action, view: &GameView) -> String {
    match action {
        coup_core::Action::Assassinate => s::fill(
            s::ASSASSINATE_TITLE,
            &[("n", view.thresholds.assassinate.to_string())],
        ),
        coup_core::Action::Coup => s::fill(
            s::COUP_TITLE,
            &[("n", view.thresholds.coup.to_string())],
        ),
        other => content::action_title(other),
    }
}
