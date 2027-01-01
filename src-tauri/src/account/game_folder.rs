use std::path::PathBuf;

use super::{Account, Effect};
use crate::{ids::Id, settings::model::Source, storage::installations::Installation};

impl Account {
    pub fn installation(&self) -> Option<&Installation> {
        let root = self.root.as_ref()?;
        self.installations.iter().find(|found| found.root == *root)
    }

    pub(super) fn discover(&mut self, out: &mut Vec<Effect>) {
        if self.discovery.is_none() {
            let tag = self.tag();
            self.discovery = Some(tag);
            out.push(Effect::Discover {
                tag,
                chosen: self.chosen.clone(),
                last: self.last.clone(),
            });
        }
    }

    pub(super) fn discovered(
        &mut self,
        tag: Id,
        installations: Vec<Installation>,
        out: &mut Vec<Effect>,
    ) {
        if self.discovery != Some(tag) {
            return;
        }
        self.discovery = None;
        let at = |root: &PathBuf| installations.iter().find(|found| found.root == *root);
        let next = match &self.chosen {
            Some(chosen) => at(chosen),
            None => sole(installations.iter().filter(|found| found.running))
                .or_else(|| sole(installations.iter()))
                .or_else(|| at(self.last.as_ref()?)),
        }
        .cloned();
        let is_bound =
            self.selects(Source::Mod) && (self.usable().is_some() || self.disk.is_saving());
        let pinned = self
            .installations
            .iter()
            .find(|known| is_bound && Some(&known.root) == self.root.as_ref())
            .cloned();
        self.installations = installations;
        self.pin(pinned.or(next), out);
        self.disk.want_read(false);
    }

    pub(super) fn pin(&mut self, installation: Option<Installation>, out: &mut Vec<Effect>) {
        let root = installation.as_ref().map(|found| found.root.clone());
        if let Some(installation) = installation
            && self
                .installations
                .iter()
                .all(|known| known.root != installation.root)
        {
            self.installations.push(installation);
        }
        if self.root == root {
            return;
        }
        self.root = root;
        self.game_account = None;
        self.registration = None;
        if self.root.is_some() && self.last != self.root {
            self.last = self.root.clone();
            self.save_setup(out);
        }
        self.disk.forget_file();
        if self.selects(Source::Mod) && self.held.is_some() {
            self.switch(self.selected, false, out);
        }
    }
}

fn sole<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    items.next().filter(|_| items.next().is_none())
}
