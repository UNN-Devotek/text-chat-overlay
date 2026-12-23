use super::{Account, Effect};
use crate::{ids::Id, settings::model::Source, storage::installations::Installation};

impl Account {
    pub(super) fn discover(&mut self, out: &mut Vec<Effect>) {
        if self.discovery.is_none() {
            let tag = self.tag();
            self.discovery = Some(tag);
            out.push(Effect::Discover {
                tag,
                chosen: self.chosen.clone(),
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
        let next = match &self.chosen {
            Some(chosen) => installations.iter().find(|found| found.root == *chosen),
            None => installations.first().filter(|_| installations.len() == 1),
        }
        .cloned();
        let is_bound = self.selects(Source::Mod) && self.held.is_some();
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
        self.disk.forget_file();
        if self.selects(Source::Mod) && self.held.is_some() {
            self.switch(self.selected, false, out);
        }
    }
}
