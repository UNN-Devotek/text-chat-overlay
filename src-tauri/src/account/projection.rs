use super::{
    Account,
    disk::{Save, TokenFile},
};
use crate::{
    ids::Millis,
    ipc::types::{self, AccountStatus, Choice},
    settings::model::{AccountRef, Source},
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
        let status = self.status();
        types::Account {
            selected_root,
            roots,
            choices: self.choices(),
            selected: self
                .selected
                .filter(|_| self.held.is_some() || status == AccountStatus::Unreadable),
            status,
            name_entry: self.name_entry(status),
            can_sign_in: self.sign_in_page.is_some(),
            sign_in_failed: self.sign_in_failed,
            refresh_unsaved: self.disk.save == Save::Failed,
            onboarded,
        }
    }

    fn status(&self) -> AccountStatus {
        if self.sign_in.is_some() {
            return AccountStatus::SigningIn;
        }
        if self.signed_out {
            return AccountStatus::SignedOut;
        }
        match self.named() {
            Some(held) => self.obstacle(&held).unwrap_or(AccountStatus::Ready),
            None if self.selects(Source::Mod) && self.disk.file == TokenFile::Unreadable => {
                AccountStatus::Unreadable
            }
            None => AccountStatus::None,
        }
    }

    fn name_entry(&self, status: AccountStatus) -> Option<String> {
        let id = self.unnamed()?;
        matches!(
            status,
            AccountStatus::NameNeeded | AccountStatus::Invalid | AccountStatus::Unregistered
        )
        .then(|| self.names.get(&id).cloned().unwrap_or_default())
    }

    fn choices(&self) -> Vec<Choice> {
        let service = self
            .disk
            .service
            .iter()
            .map(|held| (Source::Service, held.id, Some(held)));
        let accounts = self
            .disk
            .accounts
            .iter()
            .map(|entry| (Source::Mod, entry.id, entry.credential.as_ref()));
        let mut choices: Vec<Choice> = service
            .chain(accounts)
            .map(|(source, id, stored)| {
                let account = AccountRef { source, id };
                let held = self
                    .held
                    .as_ref()
                    .filter(|_| self.selected == Some(account));
                Choice {
                    account,
                    expiry_ms: held.or(stored).map(|pair| Millis(pair.expires_ms)),
                    available: stored.is_some(),
                }
            })
            .collect();
        choices.sort_by_key(|choice| choice.account.id);
        choices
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
