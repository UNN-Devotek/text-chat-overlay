use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::bus::Bus;
use super::kwin_rule::KwinRule;
use super::kwin_script::KwinScript;
use super::stacking::LiveMapping;
use crate::platform::{AppliedState, OutputStacking, WindowError};

const RULE_LIMIT: Duration = Duration::from_secs(8);
const SCRIPT_LIMIT: Duration = Duration::from_secs(3);

/// Uses the fullscreen script. Falls back to the window rule if KWin rejects the script.
pub struct KwinStacking {
    script: KwinScript,
    rule: KwinRule,
    mapping: Cell<Option<u32>>,
    live_mapping: LiveMapping,
    scripted_mapping: Cell<Option<u32>>,
    needs_rule: Cell<bool>,
}

impl KwinStacking {
    pub fn new(bus: Bus, config: PathBuf, live_mapping: LiveMapping) -> Self {
        Self {
            script: KwinScript::new(bus.clone()),
            rule: KwinRule::new(config, bus),
            mapping: Cell::new(None),
            live_mapping,
            scripted_mapping: Cell::new(None),
            needs_rule: Cell::new(false),
        }
    }

    /// Each map of the overlay has its own number, because the script ends with the window.
    pub fn set_mapping(&self, mapping: Option<u32>) {
        self.mapping.set(mapping);
    }

    /// The rule goes first, because only the script ends with the window.
    pub fn clean_up(&self, limit: Duration) -> Result<(), WindowError> {
        let deadline = Instant::now() + limit;
        let rule = self.rule.reconcile(false, deadline);
        let script = self.script.unload(deadline);
        rule.and(script)
    }

    fn has_script(&self) -> Result<bool, WindowError> {
        let mapping = self.mapping.get();
        let deadline = Instant::now() + SCRIPT_LIMIT;
        if self.scripted_mapping.get() != mapping {
            self.script.unload(deadline)?;
            self.scripted_mapping.set(None);
        }
        if mapping.is_none() || self.needs_rule.get() {
            return Ok(false);
        }
        let loaded = if self.scripted_mapping.get().is_none() {
            self.script.load(deadline)?
        } else {
            match self.script.is_loaded(deadline) {
                Err(WindowError::NotFound) => self.script.load(deadline)?,
                loaded => loaded?,
            }
        };
        if loaded {
            self.scripted_mapping.set(mapping);
        } else if self.live_mapping.get() == mapping {
            self.needs_rule.set(true);
        } else {
            // The script ended with the window. The next map loads it again.
            self.scripted_mapping.set(None);
        }
        Ok(loaded)
    }
}

impl OutputStacking for KwinStacking {
    fn reconcile(&self, wanted: bool) -> Result<AppliedState, WindowError> {
        let has_script = self.has_script()?;
        let wants_rule = wanted && self.needs_rule.get();
        let rule = self
            .rule
            .reconcile(wants_rule, Instant::now() + RULE_LIMIT)?;
        Ok(if has_script {
            AppliedState::Elevated
        } else {
            rule
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::bus::tests::PrivateBus;
    use super::super::command::find_program;
    use super::super::kwin_script::tests::{Kwin, serve};
    use super::super::tests::Folder;
    use super::*;

    #[test]
    fn loads_one_script_per_map_and_unloads_it() {
        let live = LiveMapping::default();
        let folder = Folder::new("kwin-script");
        let mut bus = PrivateBus::new();
        let options = Kwin {
            has_constraints: true,
            ..Kwin::default()
        };
        let kwin = serve(&mut bus, options);
        let stacking = KwinStacking::new(bus.client(), folder.0.clone(), live.clone());
        assert_eq!(stacking.reconcile(false), Ok(AppliedState::Ordinary));
        for mapping in [1, 1, 2] {
            live.set(Some(mapping));
            stacking.set_mapping(Some(mapping));
            assert_eq!(stacking.reconcile(true), Ok(AppliedState::Elevated));
        }
        assert_eq!(kwin.lock().unwrap().count("loadScript"), 2);
        assert_eq!(kwin.lock().unwrap().scripts.len(), 1);
        live.set(None);
        stacking.set_mapping(None);
        assert_eq!(stacking.reconcile(true), Ok(AppliedState::Ordinary));
        assert!(kwin.lock().unwrap().scripts.is_empty());
        assert_eq!(kwin.lock().unwrap().count("reconfigure"), 0);
    }

    #[test]
    fn uses_the_rule_when_kwin_has_no_constraints() {
        if find_program("kwriteconfig6").is_none() {
            eprintln!("skipped: KDE configuration tools are missing");
            return;
        }
        let live = LiveMapping::default();
        let folder = Folder::new("kwin-fallback");
        let mut bus = PrivateBus::new();
        let kwin = serve(&mut bus, Kwin::default());
        let stacking = KwinStacking::new(bus.client(), folder.0.clone(), live.clone());
        live.set(Some(1));
        stacking.set_mapping(Some(1));
        assert_eq!(stacking.reconcile(false), Ok(AppliedState::Ordinary));
        assert_eq!(stacking.reconcile(true), Ok(AppliedState::Elevated));
        live.set(Some(2));
        stacking.set_mapping(Some(2));
        assert_eq!(stacking.reconcile(true), Ok(AppliedState::Elevated));
        assert_eq!(kwin.lock().unwrap().count("loadScript"), 1);
        assert_eq!(stacking.clean_up(Duration::from_secs(20)), Ok(()));
        assert_eq!(kwin.lock().unwrap().count("reconfigure"), 2);
    }

    #[test]
    fn an_unmap_during_the_load_does_not_select_the_rule() {
        let live = LiveMapping::default();
        let folder = Folder::new("kwin-unmapped");
        let mut bus = PrivateBus::new();
        let kwin = serve(&mut bus, Kwin::default());
        let stacking = KwinStacking::new(bus.client(), folder.0.clone(), live.clone());
        stacking.set_mapping(Some(1));
        assert_eq!(stacking.reconcile(true), Ok(AppliedState::Ordinary));
        assert!(!folder.0.join("kwinrulesrc").exists());

        kwin.lock().unwrap().has_constraints = true;
        live.set(Some(2));
        stacking.set_mapping(Some(2));
        assert_eq!(stacking.reconcile(true), Ok(AppliedState::Elevated));
        assert_eq!(kwin.lock().unwrap().count("reconfigure"), 0);
    }

    #[test]
    fn cleanup_removes_the_rule_within_the_limit_when_the_unload_hangs() {
        if find_program("kwriteconfig6").is_none() {
            eprintln!("skipped: KDE configuration tools are missing");
            return;
        }
        let live = LiveMapping::default();
        let folder = Folder::new("kwin-slow");
        let mut bus = PrivateBus::new();
        let options = Kwin {
            has_constraints: true,
            keeps_scripts: true,
            ..Kwin::default()
        };
        let kwin = serve(&mut bus, options);
        let stacking = KwinStacking::new(bus.client(), folder.0.clone(), live);
        stacking.set_mapping(Some(1));
        assert_eq!(stacking.reconcile(false), Ok(AppliedState::Elevated));
        let rules = folder.0.join("kwinrulesrc");
        let owned = "[General]\ncount=1\nrules=text-chat-overlay-keepabove\n\n\
                     [text-chat-overlay-keepabove]\nabove=true\n";
        std::fs::write(&rules, owned).unwrap();

        let started = Instant::now();
        let limit = Duration::from_secs(3);
        assert_eq!(stacking.clean_up(limit), Err(WindowError::TimedOut));
        assert!(started.elapsed() < limit + Duration::from_millis(500));
        assert!(
            !std::fs::read_to_string(&rules)
                .unwrap()
                .contains("keepabove")
        );
        assert_eq!(kwin.lock().unwrap().count("reconfigure"), 1);
    }
}
