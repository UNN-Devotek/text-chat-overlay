//! The file of the in-game mod. Only the two token fields of one account ever change.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use secrecy::ExposeSecret;
use serde_json::Value;

use super::{MAX_BYTES, Pause, StoreError};
use crate::{
    account::{Credential, ModAccount, SaveOutcome, Ticket},
    ids::PlayerId,
    storage::{
        files::{FileError, Staged, read_bounded},
        installations::token_file,
    },
};

pub struct Renewal<'a> {
    pub root: &'a Path,
    pub credential: &'a Credential,
    pub known: Option<&'a Credential>,
    pub retry: bool,
    pub game_running: bool,
}

pub fn read(root: &Path, pause: Pause) -> Result<Vec<ModAccount>, StoreError> {
    let (_, document) = load(root, pause)?;
    accounts(&document).ok_or(StoreError::Malformed)
}

pub fn save(renewal: &Renewal, ticket: &Ticket, pause: Pause) -> SaveOutcome {
    let mut baseline = renewal.known.cloned();
    if !renewal.retry {
        if let Ok((_, document)) = load(renewal.root, pause)
            && let Some(stored) = stored(&document, renewal.credential.id)
        {
            baseline = Some(stored);
        }
        if renewal.game_running {
            pause(Duration::from_millis(250));
        }
    }
    match replace(renewal, baseline.as_ref(), ticket, pause) {
        Ok(outcome) => outcome,
        Err(StoreError::File(FileError::Superseded)) => SaveOutcome::Superseded,
        Err(error) => {
            log::warn!("token file not saved: {error:?}");
            SaveOutcome::Failed { baseline }
        }
    }
}

fn replace(
    renewal: &Renewal,
    baseline: Option<&Credential>,
    ticket: &Ticket,
    pause: Pause,
) -> Result<SaveOutcome, StoreError> {
    let renewed = renewal.credential;
    let (path, mut document) = load(renewal.root, pause)?;
    let stored = stored(&document, renewed.id).ok_or(StoreError::Malformed)?;
    if stored.same_pair(renewed) {
        return Ok(SaveOutcome::Saved);
    }
    if !baseline.is_some_and(|baseline| baseline.same_pair(&stored)) {
        return Ok(SaveOutcome::Changed(stored));
    }
    let entry = &mut document["tokens"][renewed.id.to_string()];
    entry["token"] = renewed.token.expose_secret().into();
    entry["expiresAt"] = renewed.expires_ms.into();
    let bytes = serde_json::to_vec(&document).map_err(|_| StoreError::Malformed)?;
    if bytes.len() > MAX_BYTES {
        return Err(FileError::TooLarge.into());
    }
    Staged::write(&path, &bytes)?.commit(|| ticket.is_current())?;
    Ok(SaveOutcome::Saved)
}

fn load(root: &Path, pause: Pause) -> Result<(PathBuf, Value), StoreError> {
    let mut delays = [100, 300, 900].into_iter();
    loop {
        let path = token_file(root).map_err(StoreError::Locate)?;
        let result = read_bounded(&path, MAX_BYTES)
            .map_err(StoreError::File)
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|_| StoreError::Malformed));
        let error = match result {
            Ok(document) => return Ok((path, document)),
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

/// `None` if the shape is wrong. Keys that are not canonical IDs are not selectable.
fn accounts(document: &Value) -> Option<Vec<ModAccount>> {
    let Some(tokens) = document.as_object()?.get("tokens") else {
        return Some(Vec::new());
    };
    let mut accounts: Vec<ModAccount> = tokens
        .as_object()?
        .iter()
        .filter_map(|(key, entry)| {
            let id = key.parse().ok()?;
            Some(ModAccount {
                id,
                credential: credential(id, entry),
            })
        })
        .collect();
    accounts.sort_by_key(|account| account.id);
    Some(accounts)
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
        token: token.into(),
        expires_ms,
    })
}
