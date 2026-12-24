use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::command::{CommandError, find_program, run};
use super::session::{Desktop, Session};
use super::{WM_CLASS, is_game_class};
use crate::platform::{ForegroundSampler, Owner, WindowError};

const TIME_LIMIT: Duration = Duration::from_millis(500);
const MAX_CRASHES: u32 = 3;
const HYPRCTL: &str = "hyprctl";

struct Tool {
    name: &'static str,
    path: PathBuf,
}

/// Asks a helper program for the class of the active window. `Unsupported` means that no working
/// helper is left.
pub struct HelperSampler {
    tools: Vec<Tool>,
    crashes: u32,
}

impl HelperSampler {
    /// None if the session has no usable helper.
    pub fn new(session: Session) -> Option<Self> {
        let names: &[&str] = match session.desktop {
            Desktop::Hyprland => &[HYPRCTL],
            Desktop::KwinWayland => &["kdotool", "xdotool"],
            Desktop::X11 => &["xdotool", "kdotool"],
            Desktop::OtherWayland | Desktop::Gamescope => &[],
        };
        let tools: Vec<_> = names
            .iter()
            .filter_map(|name| {
                let path = find_program(name)?;
                Some(Tool { name, path })
            })
            .collect();
        (!tools.is_empty()).then_some(Self { tools, crashes: 0 })
    }
}

impl ForegroundSampler for HelperSampler {
    fn sample(&mut self) -> Result<Owner, WindowError> {
        loop {
            let tool = self.tools.first().ok_or(WindowError::Unsupported)?;
            let hyprland = tool.name == HYPRCTL;
            let mut command = Command::new(&tool.path);
            command.args(if hyprland {
                ["activewindow", "-j"]
            } else {
                ["getactivewindow", "getwindowclassname"]
            });
            let result = run(command, TIME_LIMIT);
            if result == Err(CommandError::NotStarted) {
                self.tools.remove(0);
                self.crashes = 0;
                continue;
            }
            if let Err(CommandError::Signal(signal)) = result {
                self.crashes += 1;
                if self.crashes == MAX_CRASHES {
                    self.tools.remove(0);
                    self.crashes = 0;
                }
                return Err(WindowError::Native(signal));
            }
            self.crashes = 0;
            let output = result?;
            let class = if hyprland {
                hyprland_class(&output)?
            } else {
                String::from_utf8_lossy(&output).trim().to_owned()
            };
            return Ok(owner(&class));
        }
    }
}

impl From<CommandError> for WindowError {
    fn from(error: CommandError) -> Self {
        match error {
            CommandError::NotStarted => Self::Unsupported,
            CommandError::TimedOut => Self::TimedOut,
            CommandError::Signal(code) | CommandError::Exit(code) => Self::Native(code),
        }
    }
}

fn hyprland_class(output: &[u8]) -> Result<String, WindowError> {
    let window: serde_json::Value =
        serde_json::from_slice(output).map_err(|_| WindowError::NotFound)?;
    let window = window.as_object().ok_or(WindowError::NotFound)?;
    if window.is_empty() {
        return Ok(String::new());
    }
    window
        .get("class")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or(WindowError::NotFound)
}

pub fn owner(class: &str) -> Owner {
    if class.is_empty() || class.eq_ignore_ascii_case("(null)") {
        Owner::Unidentified
    } else if class.eq_ignore_ascii_case(WM_CLASS) {
        Owner::Overlay
    } else if is_game_class(class) {
        Owner::Game
    } else {
        Owner::Other
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Folder;
    use super::*;

    #[test]
    fn identifies_the_owner_by_class() {
        for (class, expected) in [
            ("Text-Chat-Overlay", Owner::Overlay),
            ("Fallout76.exe", Owner::Game),
            ("project76_gamepass", Owner::Game),
            ("steam_app_1151340", Owner::Game),
            ("steam_app_11513401", Owner::Other),
            ("", Owner::Unidentified),
            ("(null)", Owner::Unidentified),
        ] {
            assert_eq!(owner(class), expected, "{class}");
        }
        assert_eq!(hyprland_class(b"{}"), Ok(String::new()));
        assert_eq!(hyprland_class(b"no socket"), Err(WindowError::NotFound));
        assert_eq!(hyprland_class(b"[]"), Err(WindowError::NotFound));
        assert_eq!(
            hyprland_class(br#"{"class":42}"#),
            Err(WindowError::NotFound)
        );
    }

    #[test]
    fn an_unstartable_helper_does_not_disable_an_available_fallback() {
        let folder = Folder::new("foreground-fallback");
        let mut sampler = HelperSampler {
            tools: vec![
                Tool {
                    name: "kdotool",
                    path: folder.0.join("missing"),
                },
                Tool {
                    name: "xdotool",
                    path: folder.script("works", "echo Fallout76.exe"),
                },
            ],
            crashes: 0,
        };
        assert_eq!(sampler.sample(), Ok(Owner::Game));
    }

    #[test]
    fn three_consecutive_crashes_switch_the_tool_and_then_end_detection() {
        let folder = Folder::new("foreground");
        let crash = folder.script("crash", "kill -6 $$");
        let mut sampler = HelperSampler {
            tools: vec![
                Tool {
                    name: "kdotool",
                    path: crash.clone(),
                },
                Tool {
                    name: "xdotool",
                    path: folder.script("works", "echo Fallout76.exe"),
                },
            ],
            crashes: 0,
        };
        for _ in 0..3 {
            assert_eq!(sampler.sample(), Err(WindowError::Native(6)));
        }
        assert_eq!(sampler.sample(), Ok(Owner::Game));

        sampler.tools[0].path = folder.script("fails", "exit 1");
        assert_eq!(sampler.sample(), Err(WindowError::Native(1)));
        sampler.tools[0].path = crash;
        for _ in 0..3 {
            assert_eq!(sampler.sample(), Err(WindowError::Native(6)));
        }
        assert_eq!(sampler.sample(), Err(WindowError::Unsupported));
    }
}
