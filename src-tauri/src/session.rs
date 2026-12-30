mod protocol;
#[cfg(all(test, feature = "loopback-relay"))]
#[path = "../../tests/overlay/session/tests.rs"]
mod tests;

use crate::{
    account::Credential,
    ids::{Channel, Id, Now},
    ipc::types::{Code, Phase, Session as Projection},
    relay::{
        transport::{self, Failure, Output},
        wire::{AuthErrorCode, ClientFrame, IncomingMessage, OutgoingMessage, PlayerListSchedule},
    },
};
use secrecy::SecretString;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);
/// Chat before `connected` means an unknown account, unless `connected` follows in this time.
const CHAT_GRACE: Duration = Duration::from_secs(3);
/// A connection that ends earlier counts as a failure in the retry delay.
const STABLE: Duration = Duration::from_secs(60);

pub enum Event {
    /// Increment generation on selection changes and sign-out. Supply the effective in-memory credential.
    Account {
        generation: Id,
        credential: Option<Credential>,
        /// The new account owns the connection that just signed in.
        keep_socket: bool,
    },
    Demand(bool),
    /// Trades the browser code on a new connection. `None` cancels.
    Exchange(Option<Exchange>),
    Shutdown,
    /// Also replaces a healthy connection.
    Retry,
    /// After system sleep. An old socket can look open for minutes.
    Resumed,
    /// Random samples are independent uniform 32-bit integers.
    Tick {
        random: u32,
    },
    Socket {
        output: Output,
        random: u32,
    },
}

pub struct Exchange {
    pub attempt: Id,
    pub code: SecretString,
    pub code_verifier: SecretString,
}

enum SignIn {
    Waiting(Exchange),
    Sent(Id),
    /// Until the new account arrives.
    Accepted,
}

#[derive(Debug)]
pub enum Effect {
    Open(Id),
    Close,
    Authenticate(ClientFrame),
    Rejected(Id, Credential, AuthErrorCode),
    Renew(Id, Credential),
    /// Answer with `Event::Account` before the next socket output.
    SignedIn {
        attempt: Id,
        credential: Credential,
    },
    ExchangeFailed {
        attempt: Id,
    },
    Playback(Vec<IncomingMessage>),
    Live(IncomingMessage),
    Schedule(PlayerListSchedule),
    Notice(Code),
}

pub struct Session {
    account: Id,
    credential: Option<Credential>,
    /// Credential of the connection and the account generation that owns it.
    sent: Option<(Id, Credential)>,
    auth_written: bool,
    /// The relay sent chat before `connected`. It names an unknown account that way.
    chat_before_connected: bool,
    rejected: Option<Credential>,
    cursor: Option<i64>,
    demand: bool,
    sign_in: Option<SignIn>,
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
    connected_at: Option<Duration>,
    slow_at: Option<Duration>,
    connected_once: bool,
    /// None until the relay has answered for this account.
    moderator: Option<bool>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            account: Id(0),
            credential: None,
            sent: None,
            auth_written: false,
            chat_before_connected: false,
            rejected: None,
            cursor: None,
            demand: false,
            sign_in: None,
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
            connected_at: None,
            slow_at: None,
            connected_once: false,
            moderator: None,
        }
    }
}

impl Session {
    pub fn moderator(&self) -> Option<bool> {
        self.moderator
    }

    pub fn projection(&self) -> Projection {
        Projection {
            phase: self.phase,
            problem: self.problem,
            moderator: self.moderator == Some(true),
        }
    }

    /// Re-arm a single monotonic timer after each dispatch.
    pub fn next_deadline(&self) -> Option<Duration> {
        [self.deadline, self.slow_at].into_iter().flatten().min()
    }

    pub fn can_send(&self) -> Option<Id> {
        (self.phase == Phase::Connected).then_some(self.generation)
    }

    /// The name that the relay knows this player by.
    pub fn own_name(&self) -> Option<&str> {
        self.credential.as_ref()?.name.as_deref()
    }

    /// Without `players` a game channel reaches nobody.
    pub fn message(
        &self,
        m: OutgoingMessage,
        players: Option<Vec<String>>,
    ) -> Result<(Id, ClientFrame), Code> {
        let id = self.can_send().ok_or(Code::Disconnected)?;
        if m.channel == Channel::Alert {
            return Err(Code::ReadOnly);
        }
        if m.channel.needs_game_context() && players.is_none() {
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
        let players = players.unwrap_or_default();
        Ok((
            id,
            ClientFrame::Message {
                message: m,
                players,
            },
        ))
    }

    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect> {
        let mut effects = Vec::new();
        let at = now.mono;
        if self.shutdown && !matches!(event, Event::Socket { .. }) {
            return effects;
        }
        match event {
            Event::Account {
                generation,
                credential,
                keep_socket,
            } => {
                if generation < self.account {
                    return effects;
                }
                if self.account != generation {
                    if !keep_socket {
                        self.stop(&mut effects);
                    } else if let Some((owner, _)) = &mut self.sent {
                        *owner = generation;
                    }
                    self.account = generation;
                    self.cursor = None;
                    self.rejected = None;
                    self.permanent = None;
                    self.connected_once = false;
                    self.moderator = None;
                }
                if matches!(self.sign_in, Some(SignIn::Accepted)) {
                    self.sign_in = None;
                }
                self.credential = credential;
            }
            Event::Demand(value) => self.demand = value,
            Event::Exchange(exchange) => {
                if exchange.is_some() || self.sign_in.is_some() {
                    self.stop(&mut effects);
                    self.permanent = None;
                }
                self.sign_in = exchange.map(SignIn::Waiting);
            }
            Event::Shutdown => {
                self.shutdown = true;
                self.demand = false;
                self.sign_in = None;
                self.credential = None;
                self.rejected = None;
                self.cursor = None;
            }
            Event::Retry => {
                self.permanent = None;
                self.rejected = None;
                match self.phase {
                    Phase::Connected => self.stop(&mut effects),
                    Phase::Backoff => self.deadline = None,
                    _ => {}
                }
            }
            Event::Resumed => {
                if self.sign_in.is_none() {
                    self.stop(&mut effects);
                }
            }
            Event::Socket { output, random } => {
                if output.generation != self.generation || !self.active {
                    return effects;
                }
                match output.event {
                    transport::Event::Closed(reason) => {
                        self.active = false;
                        self.sent = None;
                        if !std::mem::take(&mut self.closing) {
                            self.failure(at, reason, random, &mut effects);
                        }
                    }
                    event => {
                        if !self.closing && self.deadline.is_some_and(|end| at >= end) {
                            self.time_out(at, random, &mut effects);
                        }
                        if self.closing {
                            self.late(event, &mut effects);
                        } else {
                            self.socket(at, event, &mut effects);
                        }
                    }
                }
            }
            Event::Tick { random } => {
                if self.slow_at.is_some_and(|end| at >= end) {
                    self.slow_at = None;
                    self.problem.get_or_insert(Code::SlowSignIn);
                }
                if self.deadline.is_some_and(|end| at >= end) {
                    self.deadline = None;
                    if self.phase != Phase::Backoff {
                        self.time_out(at, random, &mut effects);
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
            out.push(Effect::Close);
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
        if crate::config::RELAY_URL.is_none() {
            self.stop(out);
            self.phase = Phase::Unconfigured;
            return;
        }
        if self.sign_in.is_none() && !self.may_connect(out) {
            return;
        }
        if self.active || self.deadline.is_some() {
            return;
        }
        if at < self.retry_after {
            // The code of a sign-in expires before a long delay ends.
            if self.fail_sign_in(out) {
                self.problem = Some(Code::RateLimited);
            }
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
        self.chat_before_connected = false;
        self.deadline = Some(at + TIMEOUT);
        out.push(Effect::Open(self.generation));
    }

    fn may_connect(&mut self, out: &mut Vec<Effect>) -> bool {
        let rejected = self
            .rejected
            .as_ref()
            .zip(self.credential.as_ref())
            .is_some_and(|(rejected, new)| rejected.same_sign_in(new));
        let (phase, problem) = if !self.demand {
            (Phase::Stopped, None)
        } else if self.credential.is_none() || rejected {
            (Phase::ReauthenticationRequired, None)
        } else if self.permanent.is_some() {
            (Phase::Stopped, self.permanent)
        } else {
            return true;
        };
        self.stop(out);
        self.phase = phase;
        self.problem = problem;
        false
    }
}
