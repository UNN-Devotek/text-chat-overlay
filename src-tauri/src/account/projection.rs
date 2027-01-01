use secrecy::ExposeSecret;

use super::{
    Account,
    disk::{Save, TokenFile},
};
use crate::{
    ids::Millis,
    ipc::types::{self, AccountStatus},
    settings::model::Source,
    storage::installations::Installation,
};

impl Account {
    pub fn projection(&self, onboarded: bool) -> types::Account {
        let roots = labels(&self.installations);
        let selected_root = self
            .installations
            .iter()
            .position(|found| Some(&found.root) == self.root.as_ref())
            .map(|index| roots[index].clone());
        let code = self.registration_code();
        let status = self.status(code.is_some());
        types::Account {
            selected_root,
            roots,
            selected: self
                .selected
                .filter(|_| self.held.is_some() || status == AccountStatus::Unreadable),
            name: self.named().and_then(|held| held.name),
            status,
            expiry_ms: self.held.as_ref().map(|held| Millis(held.expires_ms)),
            name_entry: self.name_entry(status),
            registration_code: code
                .filter(|_| status == AccountStatus::Registering)
                .map(str::to_owned),
            can_sign_in: self.sign_in_page.is_some(),
            sign_in_failed: self.sign_in_failed,
            refresh_unsaved: self.disk.save == Save::Failed,
            onboarded,
        }
    }

    fn status(&self, has_registration: bool) -> AccountStatus {
        if self.sign_in.is_some() {
            return AccountStatus::SigningIn;
        }
        if self.signed_out {
            return AccountStatus::SignedOut;
        }
        if has_registration {
            return AccountStatus::Registering;
        }
        match self.named() {
            Some(held) => self.obstacle(&held).unwrap_or_else(|| {
                if self
                    .registration
                    .as_ref()
                    .is_some_and(|pending| pending.id == held.id)
                {
                    AccountStatus::None
                } else {
                    AccountStatus::Ready
                }
            }),
            None if self.selects(Source::Mod) && self.disk.file == TokenFile::Unreadable => {
                AccountStatus::Unreadable
            }
            None => AccountStatus::None,
        }
    }

    fn registration_code(&self) -> Option<&str> {
        let id = self.registration.as_ref()?.id;
        if self.disk.file != TokenFile::Readable {
            return None;
        }
        self.disk
            .accounts
            .iter()
            .find(|entry| entry.id == id)?
            .registration
            .as_ref()
            .map(|registration| registration.code.expose_secret())
    }

    fn name_entry(&self, status: AccountStatus) -> Option<String> {
        let id = self.unnamed()?;
        matches!(
            status,
            AccountStatus::NameNeeded | AccountStatus::Invalid | AccountStatus::Unregistered
        )
        .then(|| self.names.get(&id).cloned().unwrap_or_default())
    }
}

/// Folder and library names without their paths. Numbers tell equal labels apart.
fn labels(installations: &[Installation]) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for installation in installations {
        let folder = |path: &std::path::Path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        };
        let name = folder(&installation.root).unwrap_or_default();
        let base = match installation.library.as_deref().and_then(folder) {
            Some(library) => format!("{name} ({library})"),
            None => name,
        };
        let mut label = base.clone();
        let mut number = 1;
        while labels.contains(&label) {
            number += 1;
            label = format!("{base} #{number}");
        }
        labels.push(label);
    }
    labels
}
