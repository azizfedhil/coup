//! Safe access to shared role names and action titles.

use coup_core::{Action, Role};
use serde_json::Value;
use std::sync::OnceLock;

const CONTENT: &str = include_str!("../../../engine/data/content.tn.json");
static PARSED: OnceLock<Option<Value>> = OnceLock::new();

/// Parses the embedded content once; a parse failure yields `None` (ids are then used as names).
fn parsed() -> Option<&'static Value> {
    PARSED
        .get_or_init(|| serde_json::from_str(CONTENT).ok())
        .as_ref()
}

fn lookup(section: &str, id: &str, field: &str) -> Option<String> {
    parsed()
        .and_then(|value| value.get(section))
        .and_then(|entries| entries.get(id))
        .and_then(|entry| entry.get(field))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Returns the Tunisian Arabic role name, falling back to its stable id.
pub fn role_name(role: Role) -> String {
    lookup("roles", role.id(), "name").unwrap_or_else(|| role.id().to_owned())
}

/// Returns the shared action title, with a stable-id fallback for missing entries.
///
/// The file hard-codes the standard thresholds in the Assassinate and Coup titles;
/// the presenter replaces those two with the live thresholds.
pub fn action_title(action: Action) -> String {
    lookup("actions", action.id(), "title").unwrap_or_else(|| action.id().to_owned())
}
