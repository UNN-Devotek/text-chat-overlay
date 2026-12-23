//! Blocking access to both credential sources. Call it on a worker, one operation at a time.

mod service;
#[cfg(test)]
mod tests;
mod token_file;

use std::{path::Path, thread, time::Duration};

use super::{
    files::{FileError, Staged, remove_stale},
    installations::TokenFileError,
};
use crate::account::{Reading, SaveJob, SaveOutcome, SavePlace};

const MAX_BYTES: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StoreError {
    Locate(TokenFileError),
    File(FileError),
    Malformed,
    /// The encryption service of the system refused.
    #[cfg(windows)]
    Protection,
}

impl From<FileError> for StoreError {
    fn from(error: FileError) -> Self {
        Self::File(error)
    }
}

/// Can block for 1300 ms while the mod writes its file. `service` is the path of
/// `credential.dat`.
pub fn read(service: Option<&Path>, game: Option<&Path>) -> Reading {
    Reading {
        service: service.and_then(|path| report("service", service::read(path))),
        accounts: game
            .and_then(|root| report("token file", token_file::read(root, &mut thread::sleep))),
    }
}

/// Can block for 7000 ms.
pub fn save(service: &Path, job: &SaveJob) -> SaveOutcome {
    match &job.place {
        SavePlace::Service => match service::write(service, &job.credential, &job.ticket) {
            Ok(()) => SaveOutcome::Saved,
            Err(StoreError::File(FileError::Superseded)) => SaveOutcome::Superseded,
            Err(error) => {
                log::warn!("service credential not saved: {error:?}");
                SaveOutcome::Failed { baseline: None }
            }
        },
        SavePlace::Mod {
            root,
            known,
            retry,
            game_running,
        } => token_file::save(
            &token_file::Renewal {
                root,
                credential: &job.credential,
                known: known.as_ref(),
                retry: *retry,
                game_running: *game_running,
            },
            &job.ticket,
            &mut thread::sleep,
            &mut Staged::write,
        ),
    }
}

/// Returns whether the file is gone.
pub fn delete_service(service: &Path) -> bool {
    match std::fs::remove_file(service) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("service credential not deleted: {:?}", error.kind());
            false
        }
        _ => true,
    }
}

/// Removes unfinished copies of an earlier run. Call it before the first save.
pub fn clean_up(service: &Path, game: Option<&Path>) {
    let token_file = game.and_then(|root| super::installations::token_file(root).ok());
    for path in [Some(service.to_owned()), token_file].iter().flatten() {
        match remove_stale(path) {
            Ok(()) | Err(FileError::Missing) => {}
            Err(error) => log::warn!("unfinished copies not removed: {error:?}"),
        }
    }
}

fn report<T>(source: &str, result: Result<T, StoreError>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(StoreError::File(FileError::Missing) | StoreError::Locate(TokenFileError::Missing)) => {
            None
        }
        Err(error) => {
            log::warn!("{source} not readable: {error:?}");
            None
        }
    }
}

type Stage<'a> = &'a mut dyn FnMut(&Path, &[u8]) -> Result<Staged, FileError>;
type Pause<'a> = &'a mut dyn FnMut(Duration);
