use std::cell::Cell;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use super::command::{find_program, run};
use super::kwin_script::SERVICE;
use super::{WM_CLASS, bus};
use crate::platform::{AppliedState, WindowError};

const FILE: &str = "kwinrulesrc";
const GROUP: &str = "text-chat-overlay-keepabove";
const RULE: [(&str, &str); 8] = [
    ("Description", "Text Chat Overlay - keep above games"),
    ("wmclass", WM_CLASS),
    ("wmclassmatch", "2"),
    ("wmclasscomplete", "false"),
    ("above", "true"),
    ("aboverule", "3"),
    ("layer", "overlay"),
    ("layerrule", "2"),
];

type Reconfigure = Box<dyn Fn(Duration) -> Result<(), WindowError> + Send>;

/// One owned group in the user's KWin rules. The group name marks it for recovery after a crash.
pub struct KwinRule {
    config: PathBuf,
    reconfigure: Reconfigure,
    /// What KWin last read, if this process changed or confirmed it.
    active: Cell<Option<bool>>,
}

impl KwinRule {
    pub fn new(config: PathBuf, bus: bus::Bus) -> Self {
        let reconfigure = move |limit| {
            let owner = bus.owner(SERVICE, limit)?;
            let object = bus::Object {
                owner: &owner,
                path: "/KWin",
                interface: "org.kde.KWin",
            };
            bus.call(object, "reconfigure", None, limit)
        };
        Self {
            config,
            reconfigure: Box::new(reconfigure),
            active: Cell::new(None),
        }
    }

    pub fn reconcile(&self, wanted: bool, deadline: Instant) -> Result<AppliedState, WindowError> {
        let text = self.read_file()?;
        if !wanted && !text.contains(GROUP) && self.active.get() != Some(true) {
            return Ok(AppliedState::Ordinary);
        }
        let names = self.read_names(deadline)?;
        if self.is_applied(wanted, &names)? {
            if self.active.get() == Some(wanted) {
                return Ok(state(wanted));
            }
        } else {
            self.active.set(Some(!wanted));
            if wanted {
                self.install(names, deadline)?;
            } else {
                self.remove(names, deadline)?;
            }
            if !self.is_applied(wanted, &self.read_names(deadline)?)? {
                return Err(WindowError::Denied);
            }
        }
        (self.reconfigure)(remaining(deadline)?)?;
        self.active.set(Some(wanted));
        Ok(state(wanted))
    }

    fn is_applied(&self, wanted: bool, names: &[String]) -> Result<bool, WindowError> {
        let group = owned_group(&self.read_file()?);
        let listed = names.iter().filter(|name| *name == GROUP).count();
        Ok(if wanted {
            let complete = |lines: Vec<String>| {
                RULE.iter()
                    .all(|(key, value)| lines.contains(&format!("{key}={value}")))
            };
            listed == 1 && group.is_some_and(complete)
        } else {
            listed == 0 && group.is_none()
        })
    }

    fn install(&self, mut names: Vec<String>, deadline: Instant) -> Result<(), WindowError> {
        for (key, value) in RULE {
            self.write(GROUP, key, value, deadline)?;
        }
        names.retain(|name| name != GROUP);
        names.push(GROUP.to_owned());
        self.write_names(&names, deadline)
    }

    fn remove(&self, mut names: Vec<String>, deadline: Instant) -> Result<(), WindowError> {
        names.retain(|name| name != GROUP);
        self.write_names(&names, deadline)?;
        // kwriteconfig6 cannot remove a group.
        let denied = |_| WindowError::Denied;
        let path = fs::canonicalize(self.config.join(FILE)).map_err(denied)?;
        let temporary = path.with_extension(format!("{WM_CLASS}.{}", std::process::id()));
        let text = without_owned_group(&self.read_file()?);
        let permissions = fs::metadata(&path).map_err(denied)?.permissions();
        fs::write(&temporary, text)
            .and_then(|()| fs::set_permissions(&temporary, permissions))
            .and_then(|()| fs::rename(&temporary, &path))
            .map_err(|_| {
                let _ = fs::remove_file(&temporary);
                WindowError::Denied
            })
    }

    fn read_file(&self) -> Result<String, WindowError> {
        match fs::read_to_string(self.config.join(FILE)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
            text => text.map_err(|_| WindowError::Denied),
        }
    }

    fn read_names(&self, deadline: Instant) -> Result<Vec<String>, WindowError> {
        let command = self.tool("kreadconfig6", "General", "rules")?;
        let output = run(command, remaining(deadline)?)?;
        let list = String::from_utf8(output).map_err(|_| WindowError::Denied)?;
        let names = list.trim().split(',').filter(|name| !name.is_empty());
        Ok(names.map(str::to_owned).collect())
    }

    fn write_names(&self, names: &[String], deadline: Instant) -> Result<(), WindowError> {
        self.write("General", "rules", &names.join(","), deadline)?;
        self.write("General", "count", &names.len().to_string(), deadline)
    }

    fn write(
        &self,
        group: &str,
        key: &str,
        value: &str,
        deadline: Instant,
    ) -> Result<(), WindowError> {
        let mut command = self.tool("kwriteconfig6", group, key)?;
        command.arg(value);
        run(command, remaining(deadline)?)?;
        Ok(())
    }

    fn tool(&self, name: &str, group: &str, key: &str) -> Result<Command, WindowError> {
        let mut command = Command::new(find_program(name).ok_or(WindowError::Unsupported)?);
        command
            .env("XDG_CONFIG_HOME", &self.config)
            .args(["--file", FILE, "--group", group, "--key", key]);
        Ok(command)
    }
}

fn state(elevated: bool) -> AppliedState {
    if elevated {
        AppliedState::Elevated
    } else {
        AppliedState::Ordinary
    }
}

fn remaining(deadline: Instant) -> Result<Duration, WindowError> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or(WindowError::TimedOut)
}

fn is_owned_header(line: &str) -> bool {
    line.trim() == format!("[{GROUP}]")
}

fn owned_group(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines().skip_while(|line| !is_owned_header(line));
    lines.next()?;
    let content = lines.take_while(|line| !line.starts_with('['));
    Some(content.map(str::to_owned).collect())
}

fn without_owned_group(text: &str) -> String {
    let mut owned = false;
    text.split_inclusive('\n')
        .filter(|line| {
            if line.starts_with('[') {
                owned = is_owned_header(line);
            }
            !owned
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::super::tests::Folder;
    use super::*;

    const USER_RULES: &str = "[$Version]\nupdate_info=a\n\n[General]\ncount=2\nrules=b-2,a-1\n\n[a-1]\nDescription=One\nwmclass=text-chat-overlay\n\n[b-2]\nDescription=Two\n";

    #[test]
    fn the_shipped_rule_file_equals_the_managed_rule() {
        let shipped =
            include_str!("../../../../packaging/linux/text-chat-overlay-keepabove.kwinrule");
        let lines: Vec<_> = shipped
            .lines()
            .filter(|line| !line.starts_with(['#', '[']) && !line.is_empty())
            .map(str::to_owned)
            .collect();
        let rule: Vec<_> = RULE
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        assert_eq!(lines, rule);
    }

    #[test]
    fn removes_only_the_owned_group() {
        let owned = format!("[{GROUP}]\nabove=true\n\n");
        let (head, tail) = USER_RULES.split_at(USER_RULES.find("[b-2]").unwrap());
        assert_eq!(
            without_owned_group(&format!("{head}{owned}{tail}")),
            USER_RULES
        );
        assert_eq!(without_owned_group(USER_RULES), USER_RULES);
    }

    /// Needs the KDE configuration tools. They touch only the temporary folder.
    #[test]
    fn installs_and_removes_the_rule_without_changing_others() {
        if find_program("kwriteconfig6").is_none() || find_program("kreadconfig6").is_none() {
            eprintln!("skipped: KDE configuration tools are missing");
            return;
        }
        let folder = Folder::new("kwinrule");
        let path = folder.0.join(FILE);
        fs::write(&path, USER_RULES).unwrap();
        let reloads = Arc::new(AtomicU32::new(0));
        let counter = reloads.clone();
        let rule = |fails: bool| {
            let counter = counter.clone();
            KwinRule {
                config: folder.0.clone(),
                active: Cell::new(None),
                reconfigure: Box::new(move |_| {
                    counter.fetch_add(1, Ordering::Relaxed);
                    if fails {
                        Err(WindowError::TimedOut)
                    } else {
                        Ok(())
                    }
                }),
            }
        };
        let reconcile = |rule: &KwinRule, wanted| {
            rule.reconcile(wanted, Instant::now() + Duration::from_secs(20))
        };

        let first = rule(false);
        assert_eq!(reconcile(&first, false), Ok(AppliedState::Ordinary));
        assert_eq!(reloads.load(Ordering::Relaxed), 0);
        assert_eq!(reconcile(&first, true), Ok(AppliedState::Elevated));
        assert_eq!(reconcile(&first, true), Ok(AppliedState::Elevated));
        assert_eq!(reloads.load(Ordering::Relaxed), 1);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("rules=b-2,a-1,{GROUP}\n")));
        assert!(text.contains("count=3\n"));

        let after_crash = rule(true);
        assert_eq!(reconcile(&after_crash, false), Err(WindowError::TimedOut));
        assert_eq!(reconcile(&after_crash, false), Err(WindowError::TimedOut));
        assert_eq!(reloads.load(Ordering::Relaxed), 3);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.trim_end(), USER_RULES.trim_end());
    }
}
