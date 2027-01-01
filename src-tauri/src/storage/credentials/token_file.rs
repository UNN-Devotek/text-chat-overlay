//! The file of the in-game mod. Only the two token fields of one account ever change.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use secrecy::ExposeSecret;
use serde_json::Value;

use super::{MAX_BYTES, Pause, Stage, StoreError};
use crate::{
    account::{Credential, ModAccount, Registration, SaveOutcome, Ticket},
    ids::{PlayerId, player_name},
    storage::{
        files::{FileError, read_bounded},
        installations::token_file,
    },
};

const MAX_MERGES: usize = 3;

struct Loaded {
    path: PathBuf,
    bytes: Vec<u8>,
    document: Value,
}

impl Loaded {
    fn check_unchanged(&self, root: &Path) -> Result<(), FileError> {
        if token_file(root).as_ref() != Ok(&self.path) {
            return Err(FileError::Changed);
        }
        match read_bounded(&self.path, MAX_BYTES) {
            Ok(bytes) if bytes == self.bytes => Ok(()),
            // The game can lock the file while it writes.
            Ok(_) | Err(FileError::Io(_)) => Err(FileError::Changed),
            Err(error) => Err(error),
        }
    }
}

pub struct Renewal<'a> {
    pub root: &'a Path,
    pub credential: &'a Credential,
    pub known: Option<&'a Credential>,
    pub retry: bool,
    pub game_running: bool,
}

pub fn read(root: &Path, pause: Pause) -> Result<Vec<ModAccount>, StoreError> {
    accounts(&load(root, pause)?.document).ok_or(StoreError::Malformed)
}

pub fn save(renewal: &Renewal, ticket: &Ticket, pause: Pause, stage: Stage) -> SaveOutcome {
    let mut baseline = renewal.known.cloned();
    if !renewal.retry {
        if let Ok(loaded) = load(renewal.root, pause)
            && let Some(stored) = stored(&loaded.document, renewal.credential.id)
        {
            baseline = Some(stored);
        }
        if renewal.game_running {
            pause(Duration::from_millis(250));
        }
    }
    let mut merges = 1;
    let result = loop {
        match merge(renewal, baseline.as_ref(), ticket, pause, stage) {
            Err(StoreError::File(FileError::Changed)) if merges < MAX_MERGES => merges += 1,
            result => break result,
        }
    };
    match result {
        Ok(outcome) => outcome,
        Err(StoreError::File(FileError::Superseded)) => SaveOutcome::Superseded,
        Err(error) => {
            log::warn!(error:?; "token file not saved");
            SaveOutcome::Failed { baseline }
        }
    }
}

/// Fails with `Changed` if another program wrote the file before the replacement.
fn merge(
    renewal: &Renewal,
    baseline: Option<&Credential>,
    ticket: &Ticket,
    pause: Pause,
    stage: Stage,
) -> Result<SaveOutcome, StoreError> {
    let renewed = renewal.credential;
    let loaded = load(renewal.root, pause)?;
    let stored = stored(&loaded.document, renewed.id).ok_or(StoreError::Malformed)?;
    if stored.same_pair(renewed) {
        return Ok(SaveOutcome::Saved);
    }
    if !baseline.is_some_and(|baseline| baseline.same_pair(&stored)) {
        return Ok(SaveOutcome::Changed(stored));
    }
    let mut document = loaded.document.clone();
    let entry = &mut document["tokens"][renewed.id.to_string()];
    entry["token"] = renewed.token.expose_secret().into();
    entry["expiresAt"] = renewed.expires_ms.into();
    let (notice, _) = split_notice(&loaded.bytes);
    let mut bytes = notice.to_vec();
    serde_json::to_writer(&mut bytes, &document).map_err(|_| StoreError::Malformed)?;
    if bytes.len() > MAX_BYTES {
        return Err(FileError::TooLarge.into());
    }
    stage(&loaded.path, &bytes)?.commit(|| {
        ticket.check()?;
        loaded.check_unchanged(renewal.root)
    })?;
    Ok(SaveOutcome::Saved)
}

fn load(root: &Path, pause: Pause) -> Result<Loaded, StoreError> {
    let mut delays = [100, 300, 900].into_iter();
    loop {
        let path = token_file(root).map_err(StoreError::Locate)?;
        let result = read_bounded(&path, MAX_BYTES)
            .map_err(StoreError::File)
            .and_then(|bytes| {
                let (_, json) = split_notice(&bytes);
                let document = serde_json::from_slice(json).map_err(|_| StoreError::Malformed)?;
                Ok((bytes, document))
            });
        let error = match result {
            Ok((bytes, document)) => {
                return Ok(Loaded {
                    path,
                    bytes,
                    document,
                });
            }
            Err(error) => error,
        };
        let is_temporary = matches!(
            error,
            StoreError::Malformed | StoreError::File(FileError::Changed | FileError::Io(_))
        );
        match delays.next() {
            Some(delay) if is_temporary => pause(Duration::from_millis(delay)),
            _ => return Err(error),
        }
    }
}

/// The mod writes a `//` warning line above the JSON.
fn split_notice(bytes: &[u8]) -> (&[u8], &[u8]) {
    let end = match bytes.iter().position(|byte| *byte == b'\n') {
        Some(newline) if bytes.starts_with(b"//") => newline + 1,
        _ => 0,
    };
    bytes.split_at(end)
}

/// `None` if the shape is wrong. Keys that are not canonical IDs are not selectable.
fn accounts(document: &Value) -> Option<Vec<ModAccount>> {
    let document = document.as_object()?;
    let mut accounts: BTreeMap<PlayerId, ModAccount> = BTreeMap::new();
    if let Some(tokens) = document.get("tokens") {
        accounts.extend(tokens.as_object()?.iter().filter_map(|(key, entry)| {
            let id = key.parse().ok()?;
            Some((
                id,
                ModAccount {
                    id,
                    credential: credential(id, entry),
                    registration: None,
                },
            ))
        }));
    }
    if let Some(registrations) = document.get("registration").and_then(Value::as_object) {
        for (id, registration) in registrations
            .iter()
            .filter_map(|(key, entry)| Some((key.parse().ok()?, registration(entry)?)))
        {
            accounts
                .entry(id)
                .or_insert(ModAccount {
                    id,
                    credential: None,
                    registration: None,
                })
                .registration = Some(registration);
        }
    }
    Some(accounts.into_values().collect())
}

fn registration(entry: &Value) -> Option<Registration> {
    let code = entry.get("code")?.as_str()?;
    let seconds = entry.get("expiresAt")?.as_i64()?;
    let expires_ms = seconds.checked_mul(1000)?;
    if expires_ms < 0 || code.trim().is_empty() || code.contains(char::is_control) {
        return None;
    }
    Some(Registration {
        code: code.into(),
        expires_ms,
    })
}

fn stored(document: &Value, id: PlayerId) -> Option<Credential> {
    credential(id, document.get("tokens")?.get(id.to_string())?)
}

fn credential(id: PlayerId, entry: &Value) -> Option<Credential> {
    let token = entry
        .get("token")?
        .as_str()
        .filter(|text| !text.is_empty())?;
    let expires = entry.get("expiresAt")?;
    let expires_ms = match expires.as_i64() {
        Some(whole) => whole,
        // The mod can write whole numbers as decimals. The cast saturates.
        None => expires.as_f64().filter(|value| *value >= 0.0)? as i64,
    };
    if expires_ms < 0 {
        return None;
    }
    Some(Credential {
        id,
        name: entry
            .get("name")
            .and_then(Value::as_str)
            .and_then(player_name),
        token: token.into(),
        expires_ms,
    })
}
