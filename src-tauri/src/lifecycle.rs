use crate::{
    ids::Now,
    ipc::types::{InputContext, Panel},
    platform::{DetectionError, GameSample, Owner, WindowError},
    settings::model::{Action, BindingTarget},
    window::{Event as Window, Host, Show, Status},
};
use std::time::Duration;
mod commands;
#[cfg(test)]
#[path = "../../tests/overlay/lifecycle/tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Setup,
    Ready,
    Quitting,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Hidden,
    Inactive,
    Active,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcuts {
    Off,
    Summon,
    Game,
    Overlay(InputContext),
}
impl Shortcuts {
    pub fn permits(
        self,
        key: BindingTarget,
        bare_printable: bool,
        conflicting_navigation: bool,
    ) -> bool {
        match self {
            Self::Off | Self::Overlay(InputContext::Capture) => false,
            Self::Summon => matches!(key, BindingTarget::Action(Action::Focus | Action::Toggle)),
            Self::Game => true,
            Self::Overlay(context) => {
                !bare_printable && (!conflicting_navigation || context == InputContext::Normal)
            }
        }
    }
}
#[derive(Debug)]
pub enum Event {
    Start { setup: bool, tray: bool },
    Setup(bool),
    TrayAvailable(bool),
    SecondLaunch,
    Game(Result<GameSample, DetectionError>),
    Foreground(Result<Owner, WindowError>),
    Detection(bool),
    SharedOutput(Option<bool>),
    Window(Status),
    Context(InputContext),
    Hide,
    Toggle,
    Focus,
    TrayShow,
    Mention,
    Activity,
    Shortcut(BindingTarget),
    Panel(Panel),
    Deadline,
    Quit,
}
#[derive(Debug, PartialEq)]
pub enum Effect {
    Window(Window),
    SocketDemand(bool),
    Shortcuts(Shortcuts),
    GameChanged(bool),
    GameRequired,
    SetupComplete { running: bool },
    Navigate(Action),
    Recall(u8),
    SaveExpandedAndFlush,
    StopWorkers,
    ReleaseHooks,
    RestorePanelsAndPin,
    RemoveStacking { budget: Duration },
    FlushDiagnostics,
    DisposeTray,
}

pub struct Lifecycle {
    host: Host,
    phase: Phase,
    intent: Intent,
    pending_second_launch: bool,
    user_hidden: bool,
    running: bool,
    presence_streak: u8,
    game_focused: bool,
    pending_focus_loss: bool,
    detection: bool,
    shared: Option<bool>,
    owner: Option<Owner>,
    stale: Option<Duration>,
    status: Status,
    context: InputContext,
    panel: Panel,
    tray: bool,
    grace: Option<Duration>,
    notify: Option<Duration>,
}
impl Lifecycle {
    pub fn new(host: Host) -> Self {
        Self {
            host,
            phase: Phase::Starting,
            intent: Intent::Hidden,
            pending_second_launch: false,
            user_hidden: false,
            running: false,
            presence_streak: 0,
            game_focused: false,
            pending_focus_loss: false,
            detection: false,
            shared: None,
            owner: None,
            stale: None,
            status: Status::default(),
            context: InputContext::Normal,
            panel: Panel::None,
            tray: false,
            grace: None,
            notify: None,
        }
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn intent(&self) -> Intent {
        self.intent
    }
    pub fn user_hidden(&self) -> bool {
        self.user_hidden
    }
    pub fn running(&self) -> bool {
        self.running
    }
    pub fn tray(&self) -> bool {
        self.tray
    }
    pub fn next_deadline(&self) -> Option<Duration> {
        [self.grace, self.stale].into_iter().flatten().min()
    }
    pub fn demand(&self) -> bool {
        self.phase != Phase::Quitting
            && (self.running || self.status.visible || self.grace.is_some())
    }
    fn gated(&self) -> bool {
        self.host == Host::Linux && self.running && self.detection && self.shared == Some(true)
    }
    fn eligible(&self) -> bool {
        if self.gated() {
            self.game_focused
        } else {
            self.running || self.phase == Phase::Setup
        }
    }
    fn game_owns_pointer(&self) -> bool {
        match self.host {
            Host::Windows => self.game_shortcuts_available(),
            Host::Linux => {
                self.running
                    && (!self.detection
                        || matches!(self.owner, Some(Owner::Game | Owner::Unidentified)))
            }
        }
    }
    fn game_shortcuts_available(&self) -> bool {
        match self.host {
            Host::Windows => self.owner == Some(Owner::Game),
            Host::Linux => self.running && (!self.detection || self.game_focused),
        }
    }
    pub fn shortcuts(&self) -> Shortcuts {
        if matches!(self.phase, Phase::Starting | Phase::Quitting)
            || self.context == InputContext::Capture
        {
            return Shortcuts::Off;
        }
        if self.status.focused {
            Shortcuts::Overlay(self.context)
        } else if self.game_shortcuts_available() {
            Shortcuts::Game
        } else if !self.tray {
            Shortcuts::Summon
        } else {
            Shortcuts::Off
        }
    }
    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        use Effect::*;
        if self.phase == Phase::Quitting {
            return vec![];
        }
        let demand = self.demand();
        let keys = self.shortcuts();
        let front = self.game_owns_pointer();
        let phase = self.phase;
        let running = self.running;
        let eligible = self.eligible();
        let mut out = vec![];
        if matches!(event, Event::Quit) {
            return self.quit(demand);
        }
        match event {
            Event::Start { setup, tray } if phase == Phase::Starting => {
                self.tray = tray;
                self.set_phase(setup, &mut out);
                if self.pending_second_launch {
                    self.recover(Show::Active, &mut out)
                } else {
                    self.automatic(&mut out)
                }
            }
            Event::Start { .. } => {}
            Event::SecondLaunch if phase == Phase::Starting => self.pending_second_launch = true,
            Event::Setup(_) if phase == Phase::Starting => {}
            Event::Setup(setup) if setup != (self.phase == Phase::Setup) => {
                self.set_phase(setup, &mut out);
                self.automatic(&mut out);
                if !setup {
                    out.push(SetupComplete {
                        running: self.running,
                    })
                }
            }
            Event::TrayAvailable(ok) => self.tray = ok,
            Event::Context(context) => self.context = context,
            Event::Game(sample) => self.presence(sample, &mut out),
            Event::Foreground(owner) => self.foreground(now.mono, owner.ok()),
            Event::Detection(active) if active != self.detection => {
                self.detection = active;
                self.seed_focus();
            }
            Event::SharedOutput(value) => self.shared = value,
            Event::Window(status) => {
                if status.visible {
                    self.grace = None
                } else if self.status.visible {
                    self.grace = Some(now.mono + Duration::from_secs(20))
                }
                self.status = status;
            }
            Event::Deadline => {
                if self.grace.is_some_and(|t| t <= now.mono) {
                    self.grace = None
                }
                if self.stale.is_some_and(|t| t <= now.mono) {
                    self.stale = None;
                    self.owner = None
                }
            }
            other if phase != Phase::Starting => self.command(now.mono, other, &mut out),
            _ => {}
        }
        if phase != Phase::Starting
            && phase == self.phase
            && (running != self.running || eligible != self.eligible())
        {
            self.automatic(&mut out);
        }
        if front != self.game_owns_pointer() {
            out.push(Window(crate::window::Event::GameForeground(
                self.game_owns_pointer(),
            )))
        }
        if keys != self.shortcuts() {
            out.push(Shortcuts(self.shortcuts()))
        }
        if demand != self.demand() {
            out.push(SocketDemand(self.demand()))
        }
        out
    }
    fn quit(&mut self, demand: bool) -> Vec<Effect> {
        use Effect::*;
        let mut out = vec![];
        self.phase = Phase::Quitting;
        self.grace = None;
        self.stale = None;
        out.extend([
            SaveExpandedAndFlush,
            Window(crate::window::Event::Shutdown),
            StopWorkers,
            Shortcuts(self::Shortcuts::Off),
            ReleaseHooks,
        ]);
        if demand {
            out.push(SocketDemand(false))
        }
        out.extend([
            RestorePanelsAndPin,
            RemoveStacking {
                budget: Duration::from_secs(5),
            },
            FlushDiagnostics,
            DisposeTray,
        ]);
        out
    }
    /// Before the first sample the game counts as focused, or the overlay would hide and show again
    /// while the game starts. That sample alone decides.
    fn seed_focus(&mut self) {
        self.pending_focus_loss = self.owner.is_none() && !self.status.focused;
        self.game_focused = self.host == Host::Linux
            && self.running
            && self.detection
            && (self.status.focused || self.owner != Some(Owner::Other));
    }
    fn foreground(&mut self, now: Duration, owner: Option<Owner>) {
        let Some(owner) = owner else {
            self.pending_focus_loss = false;
            return;
        };
        self.owner = Some(owner);
        if self.host == Host::Windows {
            self.stale = Some(now + Duration::from_secs(4));
            return;
        }
        if self.running && self.detection {
            let positive = owner != Owner::Other || self.status.focused;
            if positive || self.pending_focus_loss {
                self.game_focused = positive
            }
            self.pending_focus_loss = !positive;
        }
    }
    fn presence(&mut self, sample: Result<GameSample, DetectionError>, out: &mut Vec<Effect>) {
        let found = sample.map(|s| !s.pids.is_empty()).ok();
        if found != Some(!self.running) {
            self.presence_streak = 0;
            return;
        }
        self.presence_streak += 1;
        if self.presence_streak < if self.running { 3 } else { 2 } {
            return;
        }
        self.presence_streak = 0;
        self.running = !self.running;
        if self.host == Host::Linux || !self.running {
            // On Linux the last sample of the previous game can arrive after its end.
            self.owner = None;
        }
        self.seed_focus();
        if self.running {
            self.user_hidden = false
        } else {
            self.shared = None;
            self.stale = None
        }
        out.push(Effect::Window(Window::Running(self.running)));
        out.push(Effect::GameChanged(self.running));
    }
}
