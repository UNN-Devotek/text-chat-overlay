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
    Start {
        setup: bool,
        credential: bool,
        tray: bool,
    },
    Credential(bool),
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
    second: bool,
    hidden: bool,
    running: bool,
    streak: u8,
    focused: bool,
    miss: bool,
    detection: bool,
    shared: Option<bool>,
    owner: Option<Owner>,
    stale: Option<Duration>,
    status: Status,
    context: InputContext,
    tray: bool,
    credential: bool,
    grace: Option<Duration>,
    notify: Option<Duration>,
}
impl Lifecycle {
    pub fn new(host: Host) -> Self {
        Self {
            host,
            phase: Phase::Starting,
            intent: Intent::Hidden,
            second: false,
            hidden: false,
            running: false,
            streak: 0,
            focused: false,
            miss: false,
            detection: false,
            shared: None,
            owner: None,
            stale: None,
            status: Status::default(),
            context: InputContext::Normal,
            tray: false,
            credential: false,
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
        self.hidden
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
            && self.credential
            && (self.running || self.status.visible || self.grace.is_some())
    }
    fn gated(&self) -> bool {
        self.host == Host::Linux && self.running && self.detection && self.shared == Some(true)
    }
    fn eligible(&self) -> bool {
        if self.gated() {
            self.focused
        } else {
            self.running || self.phase == Phase::Setup
        }
    }
    fn pointer_game_front(&self) -> bool {
        match self.host {
            Host::Windows => self.game_front(),
            Host::Linux => {
                self.running
                    && (!self.detection
                        || matches!(self.owner, Some(Owner::Game | Owner::Unidentified)))
            }
        }
    }
    fn game_front(&self) -> bool {
        match self.host {
            Host::Windows => self.owner == Some(Owner::Game),
            Host::Linux => self.running && (!self.detection || self.focused),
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
        } else if self.game_front() {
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
        let front = self.pointer_game_front();
        let gate = self.gated();
        let phase = self.phase;
        let running = self.running;
        let eligible = self.eligible();
        let mut out = vec![];
        if matches!(event, Event::Quit) {
            return self.quit(demand);
        }
        if self.phase == Phase::Starting {
            match event {
                Event::SecondLaunch => self.second = true,
                Event::Start {
                    setup,
                    credential,
                    tray,
                } => {
                    self.tray = tray;
                    self.credential = credential;
                    self.set_phase(setup, &mut out);
                    if self.second {
                        self.recover(Show::Active, &mut out)
                    } else {
                        self.automatic(&mut out)
                    }
                }
                _ => {}
            }
        } else {
            match event {
                Event::Start { .. } => {}
                Event::Credential(ok) => self.credential = ok,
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
                Event::Detection(active) => {
                    self.detection = active;
                    self.miss = false;
                    if !active {
                        self.focused = false
                    }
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
                other => self.command(now.mono, other, &mut out),
            }
            if phase == self.phase
                && running == self.running
                && (gate != self.gated() || eligible != self.eligible())
            {
                self.automatic(&mut out);
            }
        }
        if front != self.pointer_game_front() {
            out.push(Window(crate::window::Event::GameForeground(
                self.pointer_game_front(),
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
    fn foreground(&mut self, now: Duration, owner: Option<Owner>) {
        let Some(owner) = owner else {
            self.miss = false;
            return;
        };
        self.owner = Some(owner);
        if self.host == Host::Windows {
            self.stale = Some(now + Duration::from_secs(4));
            return;
        }
        if self.running && self.detection {
            let positive = owner != Owner::Other || self.status.focused;
            if positive || self.miss {
                self.focused = positive
            }
            self.miss = !positive;
        }
    }
    fn presence(&mut self, sample: Result<GameSample, DetectionError>, out: &mut Vec<Effect>) {
        let found = sample.map(|s| !s.pids.is_empty()).ok();
        if found != Some(!self.running) {
            self.streak = 0;
            return;
        }
        self.streak += 1;
        if self.streak < if self.running { 3 } else { 2 } {
            return;
        }
        self.streak = 0;
        self.running = !self.running;
        self.shared = None;
        self.focused = false;
        self.miss = false;
        if self.running {
            self.hidden = false
        } else {
            self.owner = None;
            self.stale = None
        }
        out.push(Effect::Window(Window::Running(self.running)));
        out.push(Effect::GameChanged(self.running));
        self.automatic(out);
    }
}
