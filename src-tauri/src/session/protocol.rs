use super::*;
use crate::relay::{
    transport::WriteResult,
    wire::{ErrorCode, ServerFrame},
};

impl Session {
    /// Ends an unfinished exchange. The previous account then connects again.
    pub(super) fn fail_sign_in(&mut self, out: &mut Vec<Effect>) -> bool {
        let attempt = match self.sign_in.take() {
            Some(SignIn::Waiting(exchange)) => exchange.attempt,
            Some(SignIn::Sent(attempt)) => attempt,
            Some(SignIn::Accepted) | None => return false,
        };
        self.stop(out);
        out.push(Effect::ExchangeFailed { attempt });
        true
    }

    pub(super) fn time_out(&mut self, at: Duration, random: u32, out: &mut Vec<Effect>) {
        self.close(out);
        if self.chat_before_connected {
            self.refuse(AuthErrorCode::Unregistered, out);
        } else {
            self.failure(at, Failure::Io, random, out);
        }
    }

    pub(super) fn failure(
        &mut self,
        at: Duration,
        reason: Failure,
        random: u32,
        out: &mut Vec<Effect>,
    ) {
        if let Failure::Http {
            status: 404 | 408 | 429 | 500..=599,
            retry_after: Some(delay),
        } = reason
        {
            self.retry_after = at.saturating_add(delay);
        }
        if self.fail_sign_in(out) {
            return;
        }
        let terminal = match reason {
            Failure::Http { status: 429, .. } => {
                self.problem = Some(Code::RateLimited);
                None
            }
            Failure::Http {
                status: 404 | 408 | 500..=599,
                ..
            } => None,
            Failure::Http { .. } | Failure::Configuration => Some(Code::Transport),
            Failure::Certificate => Some(Code::Certificate),
            Failure::Protocol | Failure::Remote(Some(1002 | 1003 | 1007..=1010)) => {
                Some(Code::Protocol)
            }
            _ => None,
        };
        if terminal.is_some() {
            self.permanent = terminal;
            return;
        }
        if self
            .connected_at
            .take()
            .is_some_and(|since| at.saturating_sub(since) >= STABLE)
        {
            self.failures = 0;
        }
        let limit = 1000_u64 << self.failures;
        let delay = Duration::from_millis((u64::from(random) * limit) >> 32);
        self.failures = (self.failures + 1).min(4);
        self.phase = Phase::Backoff;
        self.deadline = Some((at + delay).max(self.retry_after));
    }

    pub(super) fn socket(&mut self, at: Duration, event: transport::Event, out: &mut Vec<Effect>) {
        match event {
            transport::Event::Opened if self.phase == Phase::Connecting => {
                let frame = if let Some(SignIn::Waiting(exchange)) = self.sign_in.take() {
                    self.sign_in = Some(SignIn::Sent(exchange.attempt));
                    ClientFrame::SignIn {
                        code: exchange.code,
                        code_verifier: exchange.code_verifier,
                    }
                } else if let Some(credential) = self.credential.clone() {
                    self.sent = Some((self.account, credential.clone()));
                    ClientFrame::Auth {
                        credential,
                        last_msg_got: self.cursor,
                    }
                } else {
                    return;
                };
                self.phase = Phase::Authenticating;
                self.deadline = Some(at + TIMEOUT);
                out.push(Effect::Authenticate(frame));
            }
            transport::Event::Write(WriteResult::Written)
                if self.phase == Phase::Authenticating =>
            {
                self.auth_written = true
            }
            transport::Event::Write(WriteResult::TooLarge)
                if self.phase == Phase::Authenticating =>
            {
                if !self.fail_sign_in(out) {
                    self.permanent = Some(Code::Transport);
                }
            }
            transport::Event::Frame(frame)
                if self.auth_written
                    && matches!(self.phase, Phase::Authenticating | Phase::Connected) =>
            {
                self.frame(at, frame, out)
            }
            _ => {}
        }
    }

    /// A changed or rejected credential stays true after the decision to close.
    pub(super) fn late(&mut self, event: transport::Event, out: &mut Vec<Effect>) {
        match event {
            transport::Event::Frame(ServerFrame::AuthError(code)) => self.reject(code, out),
            transport::Event::Frame(ServerFrame::NewAuthToken { token, expires_ms }) => {
                self.renew(token, expires_ms, out)
            }
            _ => {}
        }
    }

    fn refuse(&mut self, code: AuthErrorCode, out: &mut Vec<Effect>) {
        if !self.fail_sign_in(out) {
            self.reject(code, out);
            self.stop(out);
        }
    }

    fn reject(&mut self, code: AuthErrorCode, out: &mut Vec<Effect>) {
        if let Some((owner, sent)) = self.sent.take() {
            if owner == self.account {
                self.rejected = Some(sent.clone());
            }
            out.push(Effect::Rejected(owner, sent, code));
        }
    }

    fn renew(&mut self, token: SecretString, expires_ms: i64, out: &mut Vec<Effect>) {
        if let Some((owner, sent)) = &mut self.sent {
            sent.token = token;
            sent.expires_ms = expires_ms;
            if *owner == self.account && !self.shutdown {
                self.credential = Some(sent.clone());
            }
            out.push(Effect::Renew(*owner, sent.clone()));
        }
    }

    fn frame(&mut self, at: Duration, frame: ServerFrame, out: &mut Vec<Effect>) {
        match frame {
            ServerFrame::AuthError(code) => self.refuse(code, out),
            ServerFrame::NewAuthToken { token, expires_ms } => self.renew(token, expires_ms, out),
            ServerFrame::SignedIn(credential) => {
                if let Some(SignIn::Sent(attempt)) = self.sign_in {
                    self.sign_in = Some(SignIn::Accepted);
                    self.sent = Some((self.account, credential.clone()));
                    out.push(Effect::SignedIn {
                        attempt,
                        credential,
                    });
                }
            }
            // The Dev relay also answers accepted `joinServer` and `serverList` frames with `Unsupported`.
            ServerFrame::Error(ErrorCode::Unsupported) => {}
            ServerFrame::Error(ErrorCode::Other) => out.push(Effect::Notice(Code::Unavailable)),
            ServerFrame::Config(schedule) => out.push(Effect::Schedule(schedule)),
            ServerFrame::Connected {
                playback,
                moderator,
            } if self.phase == Phase::Authenticating
                && !matches!(self.sign_in, Some(SignIn::Sent(_))) =>
            {
                self.phase = Phase::Connected;
                self.connected_once = true;
                self.moderator = Some(moderator);
                self.deadline = None;
                self.slow_at = None;
                self.problem = None;
                self.connected_at = Some(at);
                self.cursor = self.cursor.max(playback.iter().map(|m| m.timestamp).max());
                out.push(Effect::Playback(playback));
            }
            ServerFrame::Connected { moderator, .. } if self.phase == Phase::Connected => {
                self.moderator = Some(moderator);
            }
            ServerFrame::Message(row) if self.phase == Phase::Connected => {
                self.cursor = self.cursor.max(Some(row.timestamp));
                out.push(Effect::Live(row));
            }
            ServerFrame::Message(_) if !self.chat_before_connected => {
                self.chat_before_connected = true;
                self.deadline = self.deadline.map(|end| end.min(at + CHAT_GRACE));
            }
            _ => {}
        }
    }
}
