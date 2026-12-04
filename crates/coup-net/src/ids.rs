//! Helpers for stable player IDs, private seat tokens, room codes, and safe names.

use coup_core::{rng::below, PlayerId, Rng};

use crate::{rng::entropy_u64, NAME_MAX_CHARS};

const ROOM_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Creates a player ID containing one entropy word as lowercase hexadecimal.
pub fn new_player_id() -> PlayerId {
    format!("p_{:016x}", entropy_u64())
}

/// Creates a 128-bit lowercase hexadecimal seat token.
pub fn new_token() -> String {
    format!("{:016x}{:016x}", entropy_u64(), entropy_u64())
}

/// Creates a six-character room code from the legacy unambiguous alphabet.
pub fn new_room_code(rng: &mut impl Rng) -> String {
    (0..6)
        .map(|_| ROOM_ALPHABET[below(rng, ROOM_ALPHABET.len())] as char)
        .collect()
}

/// Trims and uppercases a room code, returning it only if it has six allowed characters.
pub fn normalize_code(input: &str) -> Option<String> {
    let code = input.trim().to_ascii_uppercase();
    (code.len() == 6 && code.bytes().all(|byte| ROOM_ALPHABET.contains(&byte)))
        .then_some(code)
}

/// Cleans a player name and rejects empty names or names longer than the UI limit.
///
/// Whitespace runs become one ordinary space. Control and bidi override/isolate
/// characters are removed so names cannot visually reorder surrounding UI text.
pub fn clean_name(input: &str) -> Option<String> {
    let mut cleaned = String::new();
    let mut pending_space = false;

    for ch in input.trim().chars() {
        if is_bidi_control(ch) {
            continue;
        }
        if ch.is_whitespace() {
            pending_space = !cleaned.is_empty();
            continue;
        }
        if ch.is_control() {
            continue;
        }
        if pending_space {
            cleaned.push(' ');
            pending_space = false;
        }
        cleaned.push(ch);
    }

    let count = cleaned.chars().count();
    (1..=NAME_MAX_CHARS).contains(&count).then_some(cleaned)
}

fn is_bidi_control(ch: char) -> bool {
    matches!(
        ch as u32,
        0x202A..=0x202E | 0x2066..=0x2069 | 0x200E | 0x200F
    )
}
