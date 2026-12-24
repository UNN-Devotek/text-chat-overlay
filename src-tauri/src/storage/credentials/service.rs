use std::{fs, path::Path};

use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};

use super::{MAX_BYTES, StoreError};
use crate::{
    account::{Credential, Ticket},
    ids::PlayerId,
    storage::files::{FileError, Staged, check_direct_file, read_bounded},
};

#[cfg(windows)]
#[path = "protection_windows.rs"]
mod protection;

#[cfg(not(windows))]
mod protection {
    use super::StoreError;

    /// The file mode protects the credential.
    pub fn seal(plain: &[u8]) -> Result<Vec<u8>, StoreError> {
        Ok(plain.to_vec())
    }

    pub fn open(sealed: &[u8]) -> Result<Vec<u8>, StoreError> {
        Ok(sealed.to_vec())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored<'a> {
    id: u128,
    token: std::borrow::Cow<'a, str>,
    expires_at: i64,
}

pub fn read(path: &Path) -> Result<Credential, StoreError> {
    check_direct_file(path)?;
    let plain = protection::open(&read_bounded(path, MAX_BYTES)?)?;
    let stored: Stored = serde_json::from_slice(&plain).map_err(|_| StoreError::Malformed)?;
    if stored.token.is_empty() || stored.expires_at < 0 {
        return Err(StoreError::Malformed);
    }
    Ok(Credential {
        id: PlayerId(stored.id),
        name: None,
        token: stored.token.into_owned().into(),
        expires_ms: stored.expires_at,
    })
}

pub fn write(path: &Path, credential: &Credential, ticket: &Ticket) -> Result<(), StoreError> {
    let stored = Stored {
        id: credential.id.0,
        token: credential.token.expose_secret().into(),
        expires_at: credential.expires_ms,
    };
    let plain = serde_json::to_vec(&stored).map_err(|_| StoreError::Malformed)?;
    let sealed = protection::seal(&plain)?;
    if sealed.len() > MAX_BYTES {
        return Err(FileError::TooLarge.into());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(FileError::from)?;
    }
    check_direct_file(path)?;
    Staged::write(path, &sealed)?.commit(|| {
        ticket.check()?;
        check_direct_file(path)
    })?;
    Ok(())
}
