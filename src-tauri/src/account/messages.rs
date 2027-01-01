use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use secrecy::SecretString;

use super::{Credential, sign_in::Grant};
use crate::{
    ids::{Id, PlayerId},
    ipc::types::{AccountOp, Code},
    relay::wire::AuthErrorCode,
    settings::model::AccountRef,
    storage::{files::FileError, installations::Installation},
};

/// An entry of the token file. A malformed one has no credential.
#[derive(Clone, Debug)]
pub struct ModAccount {
    pub id: PlayerId,
    pub credential: Option<Credential>,
    pub registration: Option<Registration>,
}

#[derive(Clone, Debug)]
pub struct Registration {
    pub code: SecretString,
    pub expires_ms: i64,
}

#[derive(Debug)]
pub struct Reading {
    /// `None` also for a file that cannot be read or decrypted.
    pub service: Option<Credential>,
    /// Sorted by ID. `None` without a readable file.
    pub accounts: Option<Vec<ModAccount>>,
}

/// Tells the save worker whether its renewal is still the latest one.
#[derive(Clone, Debug)]
pub struct Ticket {
    number: u64,
    latest: Arc<AtomicU64>,
}

impl Ticket {
    pub(crate) fn issue(latest: &Arc<AtomicU64>) -> Self {
        Self {
            number: latest.fetch_add(1, Ordering::SeqCst) + 1,
            latest: Arc::clone(latest),
        }
    }

    pub fn is_current(&self) -> bool {
        self.latest.load(Ordering::SeqCst) == self.number
    }

    pub fn check(&self) -> Result<(), FileError> {
        self.is_current().then_some(()).ok_or(FileError::Superseded)
    }
}

#[derive(Clone, Debug)]
pub struct SaveJob {
    pub credential: Credential,
    pub place: SavePlace,
    pub ticket: Ticket,
}

#[derive(Clone, Debug)]
pub enum SavePlace {
    Service,
    Mod {
        root: PathBuf,
        /// Pair last read from or written to the file.
        known: Option<Credential>,
        /// Keep `known` as the baseline instead of reading a new one.
        retry: bool,
        game_running: bool,
    },
}

#[derive(Debug)]
pub enum SaveOutcome {
    Saved,
    /// The mod stored another pair after the baseline.
    Changed(Credential),
    Superseded,
    Failed {
        baseline: Option<Credential>,
    },
}

#[derive(Debug)]
pub enum Event {
    Started,
    GameChanged {
        running: bool,
    },
    /// The computer woke from sleep.
    Resumed,
    /// `next_deadline` passed.
    Tick,
    Op {
        request: Id,
        op: AccountOp,
    },
    Discovered {
        tag: Id,
        installations: Vec<Installation>,
    },
    Picked(Result<Installation, Code>),
    Read {
        tag: Id,
        reading: Reading,
    },
    Saved {
        tag: Id,
        outcome: SaveOutcome,
    },
    ServiceDeleted {
        tag: Id,
        deleted: bool,
    },
    /// A connection attempt starts.
    CredentialNeeded,
    /// Not for a rejected `signIn`, which is `ExchangeFailed`.
    Rejected {
        generation: Id,
        credential: Credential,
        code: AuthErrorCode,
    },
    Renewed {
        generation: Id,
        credential: Credential,
    },
    /// The server bridge read the name of the account in the game.
    Named {
        id: PlayerId,
        name: String,
    },
    BrowserOpened {
        attempt: Id,
        opened: bool,
    },
    /// `None` after a timeout or a refusal by the page.
    BrowserReturned {
        attempt: Id,
        grant: Option<Grant>,
    },
    /// Hold further output of this connection until `Effect::Credential`, which can wait for a
    /// save, or `Effect::StopSignIn`.
    SignedIn {
        attempt: Id,
        credential: Credential,
    },
    ExchangeFailed {
        attempt: Id,
    },
    Quit,
}

#[derive(Debug)]
pub enum Effect {
    Discover {
        tag: Id,
        chosen: Option<PathBuf>,
        last: Option<PathBuf>,
    },
    PickFolder,
    Read {
        tag: Id,
        root: Option<PathBuf>,
        service: bool,
    },
    Save {
        tag: Id,
        job: SaveJob,
    },
    DeleteService {
        tag: Id,
    },
    SaveSetup {
        game_directory: Option<PathBuf>,
        last_game_directory: Option<PathBuf>,
        active_account: Option<AccountRef>,
        signed_out: bool,
        names: BTreeMap<PlayerId, String>,
    },
    /// Clear chat, drafts, queue and cursor before anything else. `keep_socket` marks the
    /// connection that just signed in.
    Switched {
        generation: Id,
        keep_socket: bool,
    },
    /// The credential for the next attempt. Follows each change and each `CredentialNeeded`.
    Credential {
        generation: Id,
        credential: Option<Credential>,
    },
    StartSignIn {
        attempt: Id,
        page: &'static str,
    },
    /// Close the listener or the connection of the exchange.
    StopSignIn,
    /// Close the current connection and send `signIn` on a new one.
    Exchange {
        attempt: Id,
        grant: Grant,
    },
    Notice(Code),
    Reply {
        request: Id,
        result: Result<(), Code>,
    },
    /// All saves are done after `Quit`.
    Quiesced,
}
