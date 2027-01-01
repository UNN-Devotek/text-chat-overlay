//! Reducer for the credential sources, the selected account, sign-in and renewal.
//!
//! One disk operation runs at a time and an account change waits for a running save, so a late
//! result can never write or read the token of another account.

mod disk;
mod game_folder;
mod messages;
mod projection;
pub mod sign_in;
#[cfg(test)]
#[path = "../../tests/overlay/account/tests.rs"]
mod tests;

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use secrecy::{ExposeSecret, SecretString};

use crate::{
    ids::{Id, Now, PlayerId, player_name},
    ipc::types::{AccountOp, AccountStatus, Code},
    relay::wire::AuthErrorCode,
    settings::model::{AccountRef, Setup, Source},
    storage::installations::Installation,
};
use disk::{Disk, Save};
pub use messages::*;
use sign_in::Grant;

#[derive(Clone, Debug)]
pub struct Credential {
    pub id: PlayerId,
    /// The in-game name of the registration. The relay compares it.
    pub name: Option<String>,
    pub token: SecretString,
    /// Unix milliseconds. Informs the player only and never blocks an attempt.
    pub expires_ms: i64,
}

impl Credential {
    pub fn same_pair(&self, other: &Self) -> bool {
        self.token.expose_secret() == other.token.expose_secret()
            && self.expires_ms == other.expires_ms
    }

    /// Whether the relay answers both sign-ins alike.
    pub fn same_sign_in(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.token.expose_secret() == other.token.expose_secret()
    }
}

enum Transition {
    Select(AccountRef),
    Root(Installation),
    SignOut,
}

struct PendingRegistration {
    id: PlayerId,
    previous: Option<Credential>,
}

struct SignIn {
    attempt: Id,
    stage: Stage,
}

enum Stage {
    Browser,
    Returned(Grant),
    Exchanging,
    /// Waits for the save of the previous account.
    Accepted(Credential),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wait {
    Idle,
    Saved,
    Browser,
    Picker,
}

pub struct Account {
    sign_in_page: Option<&'static str>,
    generation: Id,
    last_tag: u64,
    disk: Disk,

    chosen: Option<PathBuf>,
    /// The last folder in use. Some launchers reveal it only through the running game.
    last: Option<PathBuf>,
    installations: Vec<Installation>,
    root: Option<PathBuf>,
    discovery: Option<Id>,
    game_running: bool,
    game_account: Option<PlayerId>,
    registration: Option<PendingRegistration>,

    selected: Option<AccountRef>,
    held: Option<Credential>,
    /// From the server bridge or the player, for accounts without a name in the token file.
    names: BTreeMap<PlayerId, String>,
    rejection: Option<(Credential, AccountStatus)>,
    signed_out: bool,
    /// `None` until this generation offered one.
    offered: Option<Option<Credential>>,
    credential_needed: bool,

    transition: Option<Transition>,
    sign_in: Option<SignIn>,
    /// The last attempt failed in the browser or at the relay.
    sign_in_failed: bool,
    waiting: Vec<(Id, Wait)>,
    quitting: bool,
    quiesced: bool,
}

impl Account {
    /// `sign_in_page` is `config::SIGN_IN_URL`. Without it the relay knows no service account.
    pub fn new(setup: &Setup, sign_in_page: Option<&'static str>) -> Self {
        Self {
            sign_in_page,
            generation: Id(1),
            last_tag: 0,
            disk: Disk::default(),
            chosen: setup.game_directory.clone(),
            last: setup.last_game_directory.clone(),
            installations: Vec::new(),
            root: None,
            discovery: None,
            game_running: false,
            game_account: None,
            registration: None,
            selected: setup.active_account.filter(|account| {
                !setup.signed_out && (sign_in_page.is_some() || account.source == Source::Mod)
            }),
            held: None,
            names: setup.names.clone(),
            rejection: None,
            signed_out: setup.signed_out,
            offered: Some(None),
            credential_needed: false,
            transition: None,
            sign_in: None,
            sign_in_failed: false,
            waiting: Vec::new(),
            quitting: false,
            quiesced: false,
        }
    }

    pub fn generation(&self) -> Id {
        self.generation
    }

    /// Also while its credential is not read yet.
    pub fn is_selected(&self) -> bool {
        self.selected.is_some()
    }

    pub fn has_credential(&self) -> bool {
        self.held.is_some()
    }

    /// No discovery and no disk operation is due.
    pub fn is_idle(&self) -> bool {
        self.discovery.is_none() && self.disk.is_idle()
    }

    /// Send `Event::Tick` at this monotonic time.
    pub fn next_deadline(&self) -> Option<Duration> {
        const POLL: Duration = Duration::from_secs(2);
        let different_game_account = self.game_running
            && self.game_account.is_some()
            && self.selects(Source::Mod)
            && self.selected.map(|selected| selected.id) != self.game_account;
        let polls = !self.quitting
            && !self.signed_out
            && self.root.is_some()
            && (self.usable().is_none() || self.registration.is_some() || different_game_account);
        (polls && self.disk.is_idle()).then(|| self.disk.read_at + POLL)
    }

    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let mut out = Vec::new();
        match event {
            Event::Saved { tag, outcome } => self.saved(tag, outcome, &mut out),
            Event::ServiceDeleted { tag, deleted } => {
                if self.disk.finish_delete(tag) && !deleted {
                    out.push(Effect::Notice(Code::Storage));
                }
            }
            Event::Op { request, .. } if self.quitting => {
                reply(&mut out, request, Err(Code::Closing));
            }
            _ if self.quitting => {}
            Event::Started => {
                self.disk.want_read(true);
                self.discover(&mut out);
            }
            Event::GameChanged { running } => {
                self.game_running = running;
                if running {
                    // A search that started before the game does not see it.
                    self.discovery = None;
                    self.discover(&mut out);
                } else {
                    self.game_account = None;
                    self.registration = None;
                }
            }
            Event::Resumed => self.disk.want_read(false),
            Event::Tick => {
                if self.next_deadline().is_some_and(|at| now.mono >= at) {
                    self.disk.want_read(false);
                }
            }
            Event::Op { request, op } => self.operate(request, op, &mut out),
            Event::Discovered { tag, installations } => {
                self.discovered(tag, installations, &mut out);
            }
            Event::Picked(result) => {
                let result = match result {
                    Ok(_) if self.transition.is_some() => Err(Code::Busy),
                    result => result,
                };
                match result {
                    Ok(installation) => {
                        self.transition = Some(Transition::Root(installation));
                        for (_, wait) in &mut self.waiting {
                            if *wait == Wait::Picker {
                                *wait = Wait::Idle;
                            }
                        }
                    }
                    Err(code) => self.reply_waiting(Wait::Picker, Err(code), &mut out),
                }
            }
            Event::Read { tag, reading } => self.read(now, tag, reading),
            Event::CredentialNeeded => {
                self.credential_needed = true;
                if self.selects(Source::Mod) {
                    self.disk.want_read(false);
                }
            }
            Event::Rejected {
                generation,
                credential,
                code,
            } => self.rejected(generation, credential, code, &mut out),
            Event::Renewed {
                generation,
                credential,
            } => self.renewed(generation, credential),
            Event::Named { id, name } => {
                self.remember_name(id, name, &mut out);
                if self.game_account != Some(id) {
                    self.game_account = Some(id);
                    self.registration.take_if(|pending| pending.id != id);
                    if self.game_running && !self.signed_out && !self.selects(Source::Service) {
                        self.disk.want_read(false);
                    }
                }
                self.follow_game(id);
            }
            Event::BrowserOpened { attempt, opened } => {
                if self.is_attempt(attempt) {
                    let result = if opened {
                        Ok(())
                    } else {
                        self.sign_in = None;
                        out.push(Effect::StopSignIn);
                        Err(Code::SignInFailed)
                    };
                    self.reply_waiting(Wait::Browser, result, &mut out);
                }
            }
            Event::BrowserReturned { attempt, grant } => {
                if self.is_attempt(attempt) {
                    self.sign_in = grant.map(|grant| SignIn {
                        attempt,
                        stage: Stage::Returned(grant),
                    });
                    if self.sign_in.is_none() {
                        self.fail_sign_in(&mut out);
                    }
                }
            }
            Event::SignedIn {
                attempt,
                credential,
            } => {
                if self.is_attempt(attempt) && self.is_exchanging() {
                    self.sign_in = Some(SignIn {
                        attempt,
                        stage: Stage::Accepted(credential),
                    });
                }
            }
            Event::ExchangeFailed { attempt } => {
                if self.is_attempt(attempt) {
                    self.fail_sign_in(&mut out);
                }
            }
            Event::Quit => self.quit(&mut out),
        }
        self.advance(&mut out);
        out
    }

    fn operate(&mut self, request: Id, op: AccountOp, out: &mut Vec<Effect>) {
        let started = match op {
            AccountOp::Discover => {
                self.discover(out);
                Ok(Wait::Idle)
            }
            AccountOp::PickFolder => {
                if self.waiting.iter().any(|(_, wait)| *wait == Wait::Picker) {
                    Err(Code::Busy)
                } else {
                    out.push(Effect::PickFolder);
                    Ok(Wait::Picker)
                }
            }
            AccountOp::Retry => {
                self.rejection = None;
                if std::mem::take(&mut self.signed_out) {
                    self.save_setup(out);
                }
                self.disk.want_read(self.disk.service.is_none());
                self.discover(out);
                Ok(Wait::Idle)
            }
            AccountOp::RetrySave => {
                self.disk.retry_save();
                Ok(Wait::Saved)
            }
            AccountOp::SignIn => self.start_sign_in(out),
            AccountOp::CancelSignIn => {
                self.cancel_sign_in(out);
                Ok(Wait::Idle)
            }
            _ if self.transition.is_some() => Err(Code::Busy),
            AccountOp::SignOut => {
                self.signed_out = true;
                self.save_setup(out);
                self.transition = Some(Transition::SignOut);
                Ok(Wait::Idle)
            }
            AccountOp::ChooseRoot { index } => usize::try_from(index)
                .ok()
                .and_then(|index| self.installations.get(index))
                .cloned()
                .map(|installation| self.transition = Some(Transition::Root(installation)))
                .map(|()| Wait::Idle)
                .ok_or(Code::Stale),
            AccountOp::SetName { name } => self.set_name(&name, out),
        };
        match started {
            Ok(wait) => self.waiting.push((request, wait)),
            Err(code) => reply(out, request, Err(code)),
        }
    }

    fn set_name(&mut self, name: &str, out: &mut Vec<Effect>) -> Result<Wait, Code> {
        let id = self.unnamed().ok_or(Code::Stale)?;
        let name = player_name(name).ok_or(Code::Invalid)?;
        self.remember_name(id, name, out);
        Ok(Wait::Idle)
    }

    fn remember_name(&mut self, id: PlayerId, name: String, out: &mut Vec<Effect>) {
        if self.names.get(&id) != Some(&name) {
            self.names.insert(id, name);
            self.save_setup(out);
        }
    }

    /// The game can run with another account of the token file.
    fn follow_game(&mut self, id: PlayerId) {
        let played = AccountRef {
            source: Source::Mod,
            id,
        };
        if self.selects(Source::Mod)
            && self.selected != Some(played)
            && self.registration.is_none()
            && self.sign_in.is_none()
            && self.transition.is_none()
            && self.stored(played).is_some()
        {
            self.transition = Some(Transition::Select(played));
        }
    }

    /// Starts whatever the last event made possible.
    fn advance(&mut self, out: &mut Vec<Effect>) {
        self.start_save(out);
        if !self.disk.is_saving() {
            if let Some(transition) = self.transition.take() {
                self.apply(transition, out);
            }
            self.continue_sign_in(out);
            self.start_save(out);
        }
        self.start_disk(out);
        self.offer_credential(out);
        if self.is_idle() {
            self.reply_waiting(Wait::Idle, Ok(()), out);
        }
        if self.disk.is_idle() {
            let saved = if self.disk.save == Save::Failed {
                Err(Code::Storage)
            } else {
                Ok(())
            };
            self.reply_waiting(Wait::Saved, saved, out);
            if self.quitting && !self.quiesced {
                self.quiesced = true;
                self.held = None;
                self.rejection = None;
                self.disk.service = None;
                self.disk.accounts.clear();
                out.push(Effect::Quiesced);
            }
        }
    }

    fn apply(&mut self, transition: Transition, out: &mut Vec<Effect>) {
        match transition {
            Transition::Select(account) => {
                self.signed_out = false;
                if self.selected != Some(account) || self.held.is_none() {
                    let stored = self.stored(account);
                    self.switch(Some(account), false, out);
                    self.disk.known = stored.clone();
                    self.held = stored;
                }
            }
            Transition::Root(installation) => {
                self.chosen = Some(installation.root.clone());
                if self.discovery.is_some() {
                    self.discovery = None;
                    self.discover(out);
                }
                self.pin(Some(installation), out);
                self.disk.want_read(false);
            }
            Transition::SignOut => {
                self.registration = None;
                self.switch(None, false, out);
                // A late result would bring the deleted credential back.
                if self.disk.is_reading() {
                    self.disk.drop_reads();
                    self.disk.want_read(false);
                }
                self.disk.service = None;
                self.disk.delete_due = true;
            }
        }
        self.save_setup(out);
    }

    fn switch(&mut self, selected: Option<AccountRef>, keep_socket: bool, out: &mut Vec<Effect>) {
        if !keep_socket {
            self.cancel_sign_in(out);
        }
        self.generation.0 += 1;
        self.selected = selected;
        if self.selects(Source::Service) {
            self.registration = None;
        }
        self.held = None;
        self.rejection = None;
        self.sign_in_failed = false;
        self.credential_needed = false;
        self.offered = None;
        self.disk.forget_account();
        out.push(Effect::Switched {
            generation: self.generation,
            keep_socket,
        });
    }

    fn rejected(
        &mut self,
        generation: Id,
        credential: Credential,
        code: AuthErrorCode,
        out: &mut Vec<Effect>,
    ) {
        if generation == self.generation && !self.is_exchanging() {
            let status = match code {
                AuthErrorCode::Expired => AccountStatus::Expired,
                AuthErrorCode::Unregistered => AccountStatus::Unregistered,
                AuthErrorCode::Invalid | AuthErrorCode::Other => AccountStatus::Invalid,
            };
            self.rejection = Some((credential, status));
            if self.selects(Source::Mod) {
                self.discover(out);
            }
        }
    }

    fn renewed(&mut self, generation: Id, credential: Credential) {
        // The connection of the previous account closed before the exchange.
        if let Some(accepted) = self.accepted() {
            if accepted.id == credential.id {
                *accepted = credential;
            }
            return;
        }
        let old = self
            .held
            .as_ref()
            .filter(|held| held.id == credential.id && !held.same_pair(&credential));
        if let Some(old) = old
            && generation == self.generation
        {
            self.hold(Credential {
                name: old.name.clone(),
                ..credential
            });
            self.disk.renewed();
        }
    }

    fn hold(&mut self, credential: Credential) {
        if self.selects(Source::Service) {
            self.disk.service = Some(credential.clone());
        }
        self.held = Some(credential);
    }

    fn quit(&mut self, out: &mut Vec<Effect>) {
        self.quitting = true;
        // An accepted credential must still be saved.
        if self.accepted().is_none() {
            self.cancel_sign_in(out);
        }
        // An unfinished sign-out must still delete the service credential.
        self.transition
            .take_if(|transition| !matches!(transition, Transition::SignOut));
        self.disk.drop_reads();
        self.disk.retry_save();
        for (request, _) in self.waiting.drain(..) {
            reply(out, request, Err(Code::Closing));
        }
    }

    fn save_setup(&self, out: &mut Vec<Effect>) {
        out.push(Effect::SaveSetup {
            game_directory: self.chosen.clone(),
            last_game_directory: self.last.clone(),
            active_account: self.selected.filter(|_| !self.signed_out),
            signed_out: self.signed_out,
            names: self.names.clone(),
        });
    }

    fn offer_credential(&mut self, out: &mut Vec<Effect>) {
        // The session takes the next credential as the accepted one.
        if self.accepted().is_some() {
            return;
        }
        let usable = self.usable();
        let is_unchanged = match (&usable, &self.offered) {
            (Some(new), Some(Some(old))) => new.same_pair(old) && new.name == old.name,
            (None, Some(None)) => true,
            _ => false,
        };
        let is_awaited =
            self.credential_needed && !(self.selects(Source::Mod) && self.disk.is_reading());
        if is_unchanged && !is_awaited {
            return;
        }
        self.credential_needed &= !is_awaited;
        self.offered = Some(usable.clone());
        out.push(Effect::Credential {
            generation: self.generation,
            credential: usable,
        });
    }

    fn usable(&self) -> Option<Credential> {
        self.named().filter(|credential| {
            !self.signed_out
                && !self.quitting
                && !(self.selects(Source::Mod)
                    && self
                        .registration
                        .as_ref()
                        .is_some_and(|pending| pending.id == credential.id))
                && self.obstacle(credential).is_none()
        })
    }

    /// The held credential as it signs in.
    fn named(&self) -> Option<Credential> {
        let held = self.held.clone()?;
        let name = held.name.or_else(|| self.names.get(&held.id).cloned());
        Some(Credential { name, ..held })
    }

    /// The selected mod account, if its name does not come from the token file.
    fn unnamed(&self) -> Option<PlayerId> {
        let held = self.held.as_ref().filter(|held| held.name.is_none())?;
        self.selects(Source::Mod).then_some(held.id)
    }

    fn obstacle(&self, credential: &Credential) -> Option<AccountStatus> {
        if self.selects(Source::Mod) && credential.name.is_none() {
            return Some(AccountStatus::NameNeeded);
        }
        self.rejection
            .as_ref()
            .filter(|(rejected, _)| rejected.same_sign_in(credential))
            .map(|(_, status)| *status)
    }

    fn stored(&self, account: AccountRef) -> Option<Credential> {
        match account.source {
            Source::Service => self
                .disk
                .service
                .clone()
                .filter(|held| held.id == account.id),
            Source::Mod => self
                .disk
                .accounts
                .iter()
                .find(|entry| entry.id == account.id)
                .and_then(|entry| entry.credential.clone()),
        }
    }

    fn selects(&self, source: Source) -> bool {
        self.selected
            .is_some_and(|selected| selected.source == source)
    }

    fn tag(&mut self) -> Id {
        self.last_tag += 1;
        Id(self.last_tag)
    }

    fn reply_waiting(&mut self, wait: Wait, result: Result<(), Code>, out: &mut Vec<Effect>) {
        self.waiting.retain(|(request, waits_for)| {
            if *waits_for == wait {
                reply(out, *request, result);
            }
            *waits_for != wait
        });
    }
}

fn reply(out: &mut Vec<Effect>, request: Id, result: Result<(), Code>) {
    out.push(Effect::Reply { request, result });
}
