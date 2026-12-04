//! Public lobby state, settings conversion, and deterministic seat planning.

use coup_core::{rng::shuffle, Config, NewPlayer, PlayerId, Rng};
use serde::{Deserialize, Serialize};

use crate::{BOT_FILL_TARGET, NAME_MAX_CHARS};

/// Lobby-controlled options that are copied into a new engine game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSettings {
    /// Player action time in minutes, clamped to the supported range 1–5.
    pub turn_minutes: u8,
    /// Whether expanded role and coin thresholds are enabled.
    pub extended: bool,
    /// Whether an underfilled game is completed with bots up to four seats.
    pub fill_bots: bool,
}

impl Default for RoomSettings {
    fn default() -> Self {
        Self { turn_minutes: 2, extended: true, fill_bots: false }
    }
}

impl RoomSettings {
    /// Returns settings with `turn_minutes` clamped to 1 through 5.
    pub fn clamped(mut self) -> Self {
        self.turn_minutes = self.turn_minutes.clamp(1, 5);
        self
    }

    /// Converts lobby options to engine configuration while retaining engine defaults.
    pub fn to_config(&self) -> Config {
        let mut config = Config::default();
        config.action_seconds = u32::from(self.turn_minutes.clamp(1, 5)) * 60;
        config.extended_mode = self.extended;
        config
    }
}

/// Public, non-secret information about one human lobby seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbySeat {
    /// Stable local player identity; it is not an authentication token.
    pub player_id: PlayerId,
    /// Cleaned display name.
    pub name: String,
    /// Whether this seat belongs to the room host.
    pub is_host: bool,
    /// Whether the transport currently reports this member as connected.
    pub connected: bool,
}

/// Complete public lobby roster and settings at a room sequence number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyView {
    /// Room-wide ordering number shared by this lobby broadcast.
    pub seq: u64,
    /// Six-character code used by players to join the room.
    pub code: String,
    /// Host player identity.
    pub host: PlayerId,
    /// Human seats in join order; bots are added only when a game starts.
    pub seats: Vec<LobbySeat>,
    /// Current host-controlled game settings.
    pub settings: RoomSettings,
    /// Maximum number of human seats accepted by this room.
    pub max_seats: u8,
}

/// Failure to turn lobby members into a game seating plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    /// The resulting table would have fewer than the engine's minimum players.
    NotEnoughPlayers,
    /// Start was requested when no lobby was available.
    NotInLobby,
    /// An engine or invalid seating-plan error represented without wire details.
    Engine(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotEnoughPlayers => formatter.write_str("not enough players to start"),
            Self::NotInLobby => formatter.write_str("room is not in the lobby"),
            Self::Engine(message) => write!(formatter, "could not start game: {message}"),
        }
    }
}

impl std::error::Error for StartError {}

/// Makes engine seats from humans followed by any requested bot fill.
///
/// Human names are preserved in join order. Bot names are shuffled from the shipped
/// Tunisian list and selected without case-insensitive collisions with human names.
pub fn plan_seating(
    humans: &[(PlayerId, String)],
    settings: &RoomSettings,
    rng: &mut impl Rng,
) -> Result<Vec<NewPlayer>, StartError> {
    if humans.len() > coup_core::rules::MAX_PLAYERS {
        return Err(StartError::Engine("too many human seats".to_string()));
    }

    let mut players: Vec<NewPlayer> = humans
        .iter()
        .map(|(id, name)| NewPlayer { id: id.clone(), name: name.clone(), is_bot: false })
        .collect();

    let bot_count = if settings.fill_bots && humans.len() < BOT_FILL_TARGET {
        BOT_FILL_TARGET - humans.len()
    } else {
        0
    };
    if players.len().saturating_add(bot_count) > coup_core::rules::MAX_PLAYERS {
        return Err(StartError::Engine("seating plan exceeds the engine's player limit".into()));
    }
    if players.len().saturating_add(bot_count) < coup_core::rules::MIN_PLAYERS {
        return Err(StartError::NotEnoughPlayers);
    }

    let mut bot_names = match serde_json::from_str::<Vec<String>>(include_str!(
        "../../../engine/data/bot-names.tn.json"
    )) {
        Ok(names) => names,
        Err(_) => Vec::new(),
    };
    shuffle(rng, &mut bot_names);

    let mut used_names: Vec<String> = humans.iter().map(|(_, name)| name.to_lowercase()).collect();
    for bot_index in 1..=bot_count {
        let available = bot_names.iter().position(|name| {
            let candidate = name.to_lowercase();
            !used_names.iter().any(|used| used == &candidate)
        });
        let name = if let Some(index) = available {
            bot_names.remove(index)
        } else {
            let fallback = format!("بوت {bot_index}");
            if fallback.chars().count() > NAME_MAX_CHARS {
                return Err(StartError::Engine("fallback bot name exceeds the name limit".into()));
            }
            fallback
        };
        let id = format!("bot_{bot_index}");
        if humans.iter().any(|(human_id, _)| human_id == &id) {
            return Err(StartError::Engine("bot identity collides with a human identity".into()));
        }
        used_names.push(name.to_lowercase());
        players.push(NewPlayer { id, name, is_bot: true });
    }

    Ok(players)
}
