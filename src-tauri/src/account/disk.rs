use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use super::{
    Account, Credential, Effect, ModAccount, PendingRegistration, Reading, SaveJob, SaveOutcome,
    SavePlace, Ticket, Transition,
};
use crate::{
    ids::{Id, Now},
    ipc::types::Code,
    settings::model::{AccountRef, Source},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TokenFile {
    #[default]
    Unread,
    Unreadable,
    Readable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Save {
    #[default]
    Clean,
    Due,
    Running,
    /// Only the held credential has the renewal.
    Failed,
}

enum Job {
    Read { service: bool },
    Save(Credential),
    Delete,
}

/// Contents of both credential sources and the queue of disk operations.
#[derive(Default)]
pub(super) struct Disk {
    pub service: Option<Credential>,
    pub accounts: Vec<ModAccount>,
    pub file: TokenFile,
    /// Pair last read from or written to the token file for the selected account.
    pub known: Option<Credential>,
    pub save: Save,
    pub delete_due: bool,
    pub read_at: Duration,
    /// Whether the read includes the service credential.
    read_due: Option<bool>,
    retry: bool,
    is_renewal: bool,
    running: Option<(Id, Job)>,
    latest_ticket: Arc<AtomicU64>,
}

impl Disk {
    pub fn is_idle(&self) -> bool {
        self.running.is_none() && !self.is_saving() && !self.is_reading() && !self.delete_due
    }

    pub fn is_saving(&self) -> bool {
        matches!(self.save, Save::Due | Save::Running)
    }

    pub fn is_reading(&self) -> bool {
        self.read_due.is_some() || matches!(self.running, Some((_, Job::Read { .. })))
    }

    pub fn want_read(&mut self, with_service: bool) {
        let is_covered =
            matches!(self.running, Some((_, Job::Read { service })) if service || !with_service);
        if !is_covered {
            self.read_due = Some(with_service || self.read_due == Some(true));
        }
    }

    pub fn drop_reads(&mut self) {
        self.read_due = None;
        self.running
            .take_if(|(_, job)| matches!(job, Job::Read { .. }));
    }

    pub fn finish_delete(&mut self, tag: Id) -> bool {
        self.running
            .take_if(|(running, job)| *running == tag && matches!(job, Job::Delete))
            .is_some()
    }

    pub fn renewed(&mut self) {
        self.save_credential();
        self.is_renewal = true;
    }

    pub fn save_credential(&mut self) {
        // Outdates the ticket of a running save.
        self.latest_ticket.fetch_add(1, Ordering::SeqCst);
        self.save = Save::Due;
        self.retry = false;
        self.is_renewal = false;
    }

    pub fn retry_save(&mut self) {
        if self.save == Save::Failed {
            self.save = Save::Due;
            self.retry = true;
        }
    }

    pub fn forget_account(&mut self) {
        self.known = None;
        self.save = Save::Clean;
    }

    fn update_entry(&mut self, credential: &Credential) {
        for entry in &mut self.accounts {
            if entry.id == credential.id {
                entry.credential = Some(credential.clone());
            }
        }
    }

    /// Repeats a running read, because it belongs to another game folder.
    pub fn forget_file(&mut self) {
        self.accounts.clear();
        self.file = TokenFile::Unread;
        if let Some((_, Job::Read { service })) = self
            .running
            .take_if(|(_, job)| matches!(job, Job::Read { .. }))
        {
            self.want_read(service);
        }
    }
}

impl Account {
    pub(super) fn read(&mut self, now: Now, tag: Id, reading: Reading) {
        let finished = self
            .disk
            .running
            .take_if(|(running, job)| *running == tag && matches!(job, Job::Read { .. }));
        let Some((_, Job::Read { service })) = finished else {
            return;
        };
        self.disk.read_at = now.mono;
        if service && self.disk.service.is_none() && self.sign_in_page.is_some() {
            self.disk.service = reading.service;
        }
        match reading.accounts {
            Some(accounts) => {
                self.disk.accounts = accounts;
                self.disk.file = TokenFile::Readable;
                self.follow_registration(now);
                self.follow_token_file();
                if let Some(id) = self.game_account {
                    self.follow_game(id);
                }
            }
            None if self.root.is_some() => self.disk.file = TokenFile::Unreadable,
            None => {}
        }
        if self.held.is_none()
            && let Some(account) = self.selected
            && account.source == Source::Service
        {
            self.held = self.stored(account);
        }
        self.select_automatically();
    }

    fn follow_registration(&mut self, now: Now) {
        if self.signed_out || self.sign_in.is_some() || self.selects(Source::Service) {
            return;
        }
        if self.registration.is_none() {
            let mut pending = self.disk.accounts.iter().filter(|entry| {
                entry
                    .registration
                    .as_ref()
                    .is_some_and(|reg| reg.expires_ms > now.unix_ms)
            });
            let candidate = match self.game_account {
                Some(id) => pending.find(|entry| entry.id == id),
                None => pending.next().filter(|_| pending.next().is_none()),
            };
            // A file change alone must not disable an already usable sign-in.
            if let Some(entry) = candidate
                && (self.usable().is_none()
                    || self.selected.is_some_and(|account| account.id != entry.id))
            {
                self.registration = Some(PendingRegistration {
                    id: entry.id,
                    previous: entry.credential.clone(),
                });
            }
        }
        if self.transition.is_none()
            && let Some(pending) = self.registration.take_if(|pending| {
                self.disk
                    .accounts
                    .iter()
                    .any(|entry| completed_registration(entry, pending))
            })
        {
            self.transition = Some(Transition::Select(AccountRef {
                id: pending.id,
                source: Source::Mod,
            }));
        }
        for entry in &mut self.disk.accounts {
            if entry
                .registration
                .as_ref()
                .is_some_and(|reg| reg.expires_ms <= now.unix_ms)
            {
                entry.registration = None;
            }
        }
    }

    fn follow_token_file(&mut self) {
        let Some(account) = self.selected.filter(|_| self.selects(Source::Mod)) else {
            return;
        };
        let is_listed = self
            .disk
            .accounts
            .iter()
            .any(|entry| entry.id == account.id);
        let Some(stored) = self.stored(account) else {
            // A healthy session keeps the credential. Only a new attempt needs another choice.
            if !is_listed && self.credential_needed && self.disk.save == Save::Clean {
                self.held = None;
                self.disk.known = None;
            }
            return;
        };
        let is_known = self
            .disk
            .known
            .as_ref()
            .is_some_and(|known| known.same_pair(&stored));
        if is_known {
            // Another program can add the name without a new token.
            if let Some(held) = &mut self.held {
                held.name = stored.name;
            }
            return;
        }
        self.disk.known = Some(stored.clone());
        if self.disk.save != Save::Due {
            self.held = Some(stored);
            self.disk.save = Save::Clean;
        }
    }

    fn select_automatically(&mut self) {
        // The file is read, but it no longer has the account.
        let is_gone = self.held.is_none()
            && self.selects(Source::Mod)
            && self.disk.file == TokenFile::Readable;
        let is_open = (self.selected.is_none() || is_gone)
            && !self.signed_out
            && self.sign_in.is_none()
            && self.registration.is_none()
            && self.transition.is_none();
        if !is_open {
            return;
        }
        let service = self.disk.service.as_ref().map(|held| AccountRef {
            source: Source::Service,
            id: held.id,
        });
        let accounts = self.disk.accounts.iter();
        let newest = accounts
            .filter_map(|entry| Some((entry.credential.as_ref()?.expires_ms, entry.id)))
            .max()
            .map(|(_, id)| AccountRef {
                source: Source::Mod,
                id,
            });
        self.transition = service.or(newest).map(Transition::Select);
    }

    pub(super) fn saved(&mut self, tag: Id, outcome: SaveOutcome, out: &mut Vec<Effect>) {
        let finished = self
            .disk
            .running
            .take_if(|(running, job)| *running == tag && matches!(job, Job::Save(_)));
        let Some((_, Job::Save(credential))) = finished else {
            return;
        };
        let is_latest = self.disk.save == Save::Running;
        match outcome {
            SaveOutcome::Saved => {
                if self.selects(Source::Mod) {
                    self.disk.update_entry(&credential);
                }
                self.disk.known = Some(credential);
                if is_latest {
                    self.disk.save = Save::Clean;
                    if self.disk.is_renewal {
                        out.push(Effect::Notice(Code::Renewed));
                    }
                }
            }
            SaveOutcome::Changed(stored) => {
                self.disk.known = Some(stored.clone());
                if is_latest {
                    self.held = Some(stored);
                    self.disk.save = Save::Clean;
                }
            }
            SaveOutcome::Superseded => {}
            SaveOutcome::Failed { baseline } => {
                self.disk.known = baseline.or(self.disk.known.take());
                if is_latest {
                    self.disk.save = Save::Failed;
                }
            }
        }
    }

    pub(super) fn start_save(&mut self, out: &mut Vec<Effect>) {
        if self.disk.running.is_some() || self.disk.save != Save::Due {
            return;
        }
        let Some(credential) = self.held.clone() else {
            self.disk.save = Save::Clean;
            return;
        };
        let place = match &self.root {
            _ if self.selects(Source::Service) => SavePlace::Service,
            Some(root) => SavePlace::Mod {
                root: root.clone(),
                known: self.disk.known.clone(),
                retry: self.disk.retry,
                game_running: self.game_running,
            },
            None => {
                self.disk.save = Save::Failed;
                return;
            }
        };
        let tag = self.tag();
        self.disk.save = Save::Running;
        self.disk.running = Some((tag, Job::Save(credential.clone())));
        out.push(Effect::Save {
            tag,
            job: SaveJob {
                credential,
                place,
                ticket: Ticket::issue(&self.disk.latest_ticket),
            },
        });
    }

    pub(super) fn start_disk(&mut self, out: &mut Vec<Effect>) {
        if self.disk.running.is_some() {
            return;
        }
        if self.disk.delete_due {
            let tag = self.tag();
            self.disk.delete_due = false;
            self.disk.running = Some((tag, Job::Delete));
            out.push(Effect::DeleteService { tag });
        } else if let Some(service) = self.disk.read_due.take()
            && (service || self.root.is_some())
        {
            let tag = self.tag();
            self.disk.running = Some((tag, Job::Read { service }));
            out.push(Effect::Read {
                tag,
                root: self.root.clone(),
                service,
            });
        }
    }
}

fn completed_registration(entry: &ModAccount, pending: &PendingRegistration) -> bool {
    entry.id == pending.id
        && entry.registration.is_none()
        && entry.credential.as_ref().is_some_and(|credential| {
            !pending
                .previous
                .as_ref()
                .is_some_and(|old| old.same_pair(credential))
        })
}
