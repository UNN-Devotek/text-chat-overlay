use super::Snapshot;
use crate::{config::CHANNEL, ids::PlayerId};
use serde::{Deserialize, Deserializer, de};
use std::{collections::BTreeSet, time::Duration};

pub const LIMIT: usize = 8192;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Xscal,
    Zfe,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum State {
    Active,
    Holding,
    Inactive,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Export {
    schema_version: u32,
    environment: String,
    provider: Provider,
    build: String,
    pub(super) session_id: String,
    pub(super) world_generation: String,
    #[serde(deserialize_with = "world_id")]
    world_id: Option<u64>,
    wanted: bool,
    pub(super) sequence: u64,
    pub(super) observation_sequence: u64,
    pub(super) observation_age_ms: f64,
    pub(super) state: State,
    own_name: String,
    #[serde(deserialize_with = "own_id")]
    own_id: Option<PlayerId>,
    server: Option<Vec<String>>,
    party: Option<Vec<String>>,
    nearby: Option<Vec<String>>,
}

fn own_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PlayerId>, D::Error> {
    let text = String::deserialize(d)?;
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().map(Some).map_err(de::Error::custom)
}

fn world_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    let text = String::deserialize(d)?;
    if text.is_empty() {
        return Ok(None);
    }
    if text.len() != 16 || !text.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(de::Error::custom("world ID"));
    }
    let id = u64::from_str_radix(&text, 16).map_err(de::Error::custom)?;
    Ok((id != 0).then_some(id))
}

fn identifier(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn normalized(value: &str) -> String {
    value.trim().to_lowercase()
}

fn valid_list(names: &[String], own: &str) -> bool {
    let mut seen = BTreeSet::from([normalized(own)]);
    names.len() <= 24
        && names
            .windows(2)
            .all(|p| p[0].encode_utf16().cmp(p[1].encode_utf16()).is_lt())
        && names.iter().all(|n| {
            !n.trim().is_empty() && n.encode_utf16().count() <= 64 && seen.insert(normalized(n))
        })
}

pub fn parse(bytes: &[u8], provider: Provider) -> Option<Export> {
    if bytes.len() > LIMIT {
        return None;
    }
    let doc: Export = serde_json::from_slice(bytes).ok()?;
    let safe = 1..=9_007_199_254_740_991;
    (doc.schema_version == 2
        && doc.environment == CHANNEL
        && doc.provider == provider
        && (1..=64).contains(&doc.build.encode_utf16().count())
        && identifier(&doc.session_id)
        && identifier(&doc.world_generation)
        && safe.contains(&doc.sequence)
        && safe.contains(&doc.observation_sequence)
        && (0.0..=60000.).contains(&doc.observation_age_ms)
        && doc.own_name.encode_utf16().count() <= 64
        && (doc.state != State::Active
            || (!doc.own_name.trim().is_empty() && doc.server.is_some()))
        && [&doc.server, &doc.party, &doc.nearby]
            .into_iter()
            .flatten()
            .all(|names| valid_list(names, &doc.own_name)))
    .then_some(doc)
}

fn roster(list: &Option<Vec<String>>) -> Option<BTreeSet<String>> {
    list.as_ref()
        .map(|names| names.iter().map(|s| normalized(s)).collect())
}

impl Export {
    pub(super) fn same_content(&self, other: &Self) -> bool {
        self.provider == other.provider
            && self.world_generation == other.world_generation
            && self.world_id == other.world_id
            && self.wanted == other.wanted
            && normalized(&self.own_name) == normalized(&other.own_name)
            && self.own_id == other.own_id
            && roster(&self.server) == roster(&other.server)
            && roster(&self.party) == roster(&other.party)
            && roster(&self.nearby) == roster(&other.nearby)
    }

    pub(super) fn snapshot(&self, observed_at: Duration) -> Option<Snapshot> {
        let mut server = self.server.clone()?;
        // The map of the game leaves out the members of the player's team.
        for name in [&self.party, &self.nearby].into_iter().flatten().flatten() {
            if !server.iter().any(|s| normalized(s) == normalized(name)) {
                server.push(name.clone());
            }
        }
        Some(Snapshot {
            world: self.world_generation.clone(),
            world_id: self.world_id,
            wanted: self.wanted,
            own_name: self.own_name.clone(),
            own_id: self.own_id,
            server,
            party: self.party.clone(),
            nearby: self.nearby.clone(),
            observed_at,
        })
    }
}
