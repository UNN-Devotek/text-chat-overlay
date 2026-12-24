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
    pub(super) sequence: u64,
    pub(super) observation_sequence: u64,
    pub(super) observation_age_ms: f64,
    pub(super) state: State,
    own_name: String,
    #[serde(deserialize_with = "own_id")]
    own_id: Option<PlayerId>,
    #[serde(deserialize_with = "list")]
    server: Option<Vec<String>>,
    #[serde(deserialize_with = "list")]
    party: Option<Vec<String>>,
    #[serde(deserialize_with = "list")]
    nearby: Option<Vec<String>>,
}

fn list<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    Option::deserialize(d)
}

fn own_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PlayerId>, D::Error> {
    let text = String::deserialize(d)?;
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().map(Some).map_err(de::Error::custom)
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
            && normalized(&self.own_name) == normalized(&other.own_name)
            && self.own_id == other.own_id
            && roster(&self.server) == roster(&other.server)
            && roster(&self.party) == roster(&other.party)
            && roster(&self.nearby) == roster(&other.nearby)
    }

    pub(super) fn snapshot(&self, observed_at: Duration) -> Option<Snapshot> {
        Some(Snapshot {
            world: self.world_generation.clone(),
            own_name: self.own_name.clone(),
            own_id: self.own_id,
            server: self.server.clone()?,
            party: self.party.clone(),
            nearby: self.nearby.clone(),
            observed_at,
        })
    }
}

impl Snapshot {
    pub(super) fn same_content(&self, other: &Self) -> bool {
        self.world == other.world
            && normalized(&self.own_name) == normalized(&other.own_name)
            && self.own_id == other.own_id
            && self
                .server
                .iter()
                .map(|s| normalized(s))
                .collect::<BTreeSet<_>>()
                == other.server.iter().map(|s| normalized(s)).collect()
            && roster(&self.party) == roster(&other.party)
            && roster(&self.nearby) == roster(&other.nearby)
    }
}
