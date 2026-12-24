use crate::ids::{PlayerId, player_name};
use serde_json::Value;
use std::collections::BTreeSet;

pub const LIMIT: usize = 32 * 1024;
/// A world can hold more than its usual 24 players.
const MAX_NAMES: usize = 48;

/// One write of a mod. `None` is unknown, an empty list is nobody.
pub struct Export {
    /// Only a difference matters, because the clock can change.
    pub time: f64,
    pub own_name: String,
    pub own_id: Option<PlayerId>,
    pub world_id: Option<u64>,
    pub wanted: bool,
    pub server: Option<Vec<String>>,
    pub party: Option<Vec<String>>,
    pub nearby: Option<Vec<String>>,
}

/// Mods of other authors write the file too, so a wrong optional field counts as missing.
pub fn parse(bytes: &[u8]) -> Option<Export> {
    let doc: Value = serde_json::from_slice(bytes).ok()?;
    let own_name = player_name(doc["name"].as_str()?)?;
    Some(Export {
        time: doc["time"].as_f64()?,
        own_id: doc["id"].as_str().and_then(|id| id.parse().ok()),
        world_id: doc["worldId"].as_str().and_then(world_id),
        wanted: doc["wanted"] == true,
        server: others(&doc["server"], &own_name),
        party: others(&doc["party"], &own_name),
        nearby: others(&doc["nearby"], &own_name),
        own_name,
    })
}

fn world_id(text: &str) -> Option<u64> {
    if text.len() != 16 || !text.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(text, 16).ok().filter(|id| *id != 0)
}

fn others(list: &Value, own_name: &str) -> Option<Vec<String>> {
    let texts: Option<Vec<&str>> = list.as_array()?.iter().map(Value::as_str).collect();
    let mut seen = BTreeSet::from([own_name.to_lowercase()]);
    let names = texts?
        .into_iter()
        .filter_map(player_name)
        .filter(|name| seen.insert(name.to_lowercase()))
        .take(MAX_NAMES);
    Some(names.collect())
}
