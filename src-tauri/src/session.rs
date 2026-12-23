mod protocol;
#[cfg(all(test, feature = "loopback-relay"))]
mod tests;

use crate::{
    account::Credential,
    ids::{Channel, Id, Now},
    ipc::types::{Code, Phase, Session as Projection},
    relay::{
        transport::{self, Failure, Output},
        wire::{AuthErrorCode, ClientFrame, IncomingMessage, OutgoingMessage},
    },
};
use secrecy::ExposeSecret;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);

pub enum Event {
    /// Increment generation on selection changes and sign-out. Supply the effective in-memory credential.
    Account {
        generation: Id,
        credential: Option<Credential>,
    },
    Visible(bool),
    GameRunning(bool),
    /// Suspend normal demand for the browser code exchange.
    Exchanging(bool),
    Shutdown,
    Retry,
    /// Random samples are independent uniform 32-bit integers.
    Tick {
        random: u32,
    },
    Socket {
        output: Output,
        random: u32,
    },
    Overloaded {
        generation: Id,
        random: u32,
    },
}

#[derive(Debug)]
pub enum Effect {
    Open(Id),
    Close(Id),
    Authenticate(Id, ClientFrame),
    Rejected(Id, Credential, AuthErrorCode),
    Renew(Id, Credential),
    Playback(Vec<IncomingMessage>),
    Live(IncomingMessage),
    Context {
        world: String,
        channels: Vec<Channel>,
    },
    Notice(Code),
}

pub struct Session {
    account: Id,
    credential: Option<Credential>,
    sent: Option<Credential>,
    auth_written: bool,
    rejected: Option<Credential>,
    cursor: Option<i64>,
    visible: bool,
    hide_at: Option<Duration>,
    running: bool,
    exchanging: bool,
    shutdown: bool,
    generation: Id,
    active: bool,
    closing: bool,
    phase: Phase,
    problem: Option<Code>,
    permanent: Option<Code>,
    deadline: Option<Duration>,
    retry_after: Duration,
    failures: u8,
    slow_at: Option<Duration>,
    offline: Option<Duration>,
    connected_once: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            account: Id(0),
            credential: None,
            sent: None,
            auth_written: false,
            rejected: None,
            cursor: None,
            visible: false,
            hide_at: None,
            running: false,
            exchanging: false,
            shutdown: false,
            generation: Id(0),
            active: false,
            closing: false,
            phase: if crate::config::RELAY_URL.is_some() {
                Phase::Stopped
            } else {
                Phase::Unconfigured
            },
            problem: None,
            permanent: None,
            deadline: None,
            retry_after: Duration::ZERO,
            failures: 0,
            slow_at: None,
            offline: None,
            connected_once: false,
        }
    }
}

impl Session {
    pub fn projection(&self) -> Projection {
        Projection {
            phase: self.phase,
            problem: self.problem,
        }
    }

    /// Re-arm a single monotonic timer after each dispatch.
    pub fn next_deadline(&self) -> Option<Duration> {
        [self.hide_at, self.deadline, self.slow_at]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn can_send(&self) -> Option<Id> {
        (self.phase == Phase::Connected).then_some(self.generation)
    }

    pub fn message(
        &self,
        m: OutgoingMessage,
        sendable: &[Channel],
    ) -> Result<(Id, ClientFrame), Code> {
        let id = self.can_send().ok_or(Code::Disconnected)?;
        if m.channel == Channel::Alert {
            return Err(Code::ReadOnly);
        }
        if m.channel.needs_game_context() && !sendable.contains(&m.channel) {
            return Err(Code::NoGameRoute);
        }
        if m.message.trim().is_empty() {
            return Err(Code::Invalid);
        }
        if m.message.chars().count() > m.channel.limit() {
            return Err(Code::TooLong);
        }
        match (&m.whisper_target, m.channel) {
            (Some(target), Channel::Dm) if !target.trim().is_empty() => {}
            (None, Channel::Dm) | (Some(_), _) => return Err(Code::WrongTarget),
            _ => {}
        }
        Ok((id, ClientFrame::Message(m)))
    }

    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let mut effects = Vec::new();
        let at = now.mono;
        if self.shutdown {
            return effects;
        }
        match event {
            Event::Account {
                generation,
                credential,
            } => {
                if generation < self.account {
                    return effects;
                }
                if self.account != generation {
                    self.stop(&mut effects);
                    self.account = generation;
                    self.cursor = None;
                    self.rejected = None;
                    self.connected_once = false;
                    self.offline = None;
                }
                self.credential = credential;
            }
            Event::Visible(value) => {
                if value {
                    self.hide_at = None;
                } else if self.visible {
                    self.hide_at = Some(at + Duration::from_secs(20));
                }
                self.visible = value;
            }
            Event::GameRunning(value) => self.running = value,
            Event::Exchanging(value) => self.exchanging = value,
            Event::Shutdown => {
                self.shutdown = true;
                self.hide_at = None;
                self.credential = None;
                self.rejected = None;
                self.cursor = None;
            }
            Event::Retry => self.permanent = None,
            Event::Socket { output, random } => {
                if output.generation != self.generation || !self.active {
                    return effects;
                }
                if let transport::Event::Closed(reason) = output.event {
                    self.active = false;
                    self.sent = None;
                    if !self.closing {
                        self.failure(at, reason, random);
                    }
                    self.closing = false;
                } else if !self.closing {
                    if self.deadline.is_some_and(|end| at >= end) {
                        self.close(&mut effects);
                        self.failure(at, Failure::Io, random);
                    } else {
                        self.socket(at, output.event, &mut effects);
                    }
                }
            }
            Event::Overloaded {
                generation: id,
                random,
            } if self.active && !self.closing && id == self.generation => {
                self.close(&mut effects);
                self.failure(at, Failure::Overload, random);
            }
            Event::Overloaded { .. } => return effects,
            Event::Tick { random } => {
                if self.hide_at.is_some_and(|end| at >= end) {
                    self.hide_at = None;
                }
                if self.slow_at.is_some_and(|end| at >= end) {
                    self.slow_at = None;
                    self.problem = Some(Code::SlowSignIn);
                }
                if self.deadline.is_some_and(|end| at >= end) {
                    self.deadline = None;
                    if self.phase != Phase::Backoff {
                        self.close(&mut effects);
                        self.failure(at, Failure::Io, random);
                    }
                }
            }
        }
        self.reconcile(at, &mut effects);
        effects
    }

    fn close(&mut self, out: &mut Vec<Effect>) {
        if self.active && !self.closing {
            self.closing = true;
            self.sent = None;
            out.push(Effect::Close(self.generation));
        }
    }

    fn stop(&mut self, out: &mut Vec<Effect>) {
        self.close(out);
        self.phase = Phase::Stopped;
        self.problem = None;
        self.deadline = None;
        self.slow_at = None;
        self.failures = 0;
    }

    fn reconcile(&mut self, at: Duration, out: &mut Vec<Effect>) {
        if self.phase == Phase::Connected && (!self.wanted() || self.credential.is_none()) {
            self.offline = Some(at);
        }
        if !self.wanted() || crate::config::RELAY_URL.is_none() {
            self.stop(out);
            if crate::config::RELAY_URL.is_none() {
                self.phase = Phase::Unconfigured;
            }
            return;
        }
        let rejected = self
            .rejected
            .as_ref()
            .zip(self.credential.as_ref())
            .is_some_and(|(a, b)| {
                a.id == b.id && a.token.expose_secret() == b.token.expose_secret()
            });
        if self.credential.is_none() || rejected {
            self.stop(out);
            self.phase = Phase::ReauthenticationRequired;
            return;
        }
        if let Some(problem) = self.permanent {
            self.stop(out);
            self.problem = Some(problem);
            return;
        }
        if self.active || self.deadline.is_some() {
            return;
        }
        if at < self.retry_after {
            self.phase = Phase::Backoff;
            self.deadline = Some(self.retry_after);
            return;
        }
        if !self.connected_once && self.slow_at.is_none() && self.problem != Some(Code::SlowSignIn)
        {
            self.slow_at = Some(at + Duration::from_secs(25));
        }
        if self.problem != Some(Code::SlowSignIn) {
            self.problem = None;
        }
        self.phase = Phase::Connecting;
        self.generation.0 += 1;
        self.active = true;
        self.auth_written = false;
        self.deadline = Some(at + TIMEOUT);
        out.push(Effect::Open(self.generation));
    }

    fn wanted(&self) -> bool {
        !self.shutdown
            && !self.exchanging
            && (self.visible || self.hide_at.is_some() || self.running)
    }
}
