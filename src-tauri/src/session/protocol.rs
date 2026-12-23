use super::*;
use crate::relay::{
    transport::WriteResult,
    wire::{ErrorCode, ServerFrame},
};

impl Session {
    pub(super) fn failure(&mut self, at: Duration, reason: Failure, random: u32) {
        if self.phase == Phase::Connected {
            self.offline = Some(at);
        }
        let terminal = match reason {
            Failure::Http {
                status: status @ (408 | 429 | 500..=599),
                retry_after,
            } => {
                if let Some(delay) = retry_after {
                    self.retry_after = at.saturating_add(delay);
                }
                if status == 429 {
                    self.problem = Some(Code::RateLimited);
                }
                None
            }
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
        let limit = 1000_u64 << self.failures;
        let delay = Duration::from_millis((u64::from(random) * limit) >> 32);
        self.failures = (self.failures + 1).min(4);
        self.phase = Phase::Backoff;
        self.deadline = Some((at + delay).max(self.retry_after));
    }

    pub(super) fn socket(&mut self, at: Duration, event: transport::Event, out: &mut Vec<Effect>) {
        match event {
            transport::Event::Opened if self.phase == Phase::Connecting => {
                let Some(credential) = self.credential.clone() else {
                    return;
                };
                self.sent = Some(credential.clone());
                self.phase = Phase::Authenticating;
                self.deadline = Some(at + TIMEOUT);
                out.push(Effect::Authenticate(
                    self.generation,
                    ClientFrame::Auth {
                        credential,
                        last_msg_got: self.cursor,
                    },
                ));
            }
            transport::Event::Write(WriteResult::Written)
                if self.phase == Phase::Authenticating =>
            {
                self.auth_written = true
            }
            transport::Event::Write(WriteResult::TooLarge)
                if self.phase == Phase::Authenticating =>
            {
                self.permanent = Some(Code::Transport);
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

    fn frame(&mut self, at: Duration, frame: ServerFrame, out: &mut Vec<Effect>) {
        match frame {
            ServerFrame::AuthError(code) => {
                if let Some(sent) = self.sent.take() {
                    self.rejected = Some(sent.clone());
                    out.push(Effect::Rejected(self.account, sent, code));
                }
                self.stop(out);
            }
            ServerFrame::NewAuthToken { token, expires_ms } => {
                if let Some(sent) = &mut self.sent {
                    sent.token = token;
                    sent.expires_ms = expires_ms;
                    self.credential = Some(sent.clone());
                    out.push(Effect::Renew(self.account, sent.clone()));
                }
            }
            ServerFrame::Error(code) => out.push(Effect::Notice(match code {
                ErrorCode::Unsupported => Code::UnsupportedMessage,
                ErrorCode::Other => Code::Unavailable,
            })),
            ServerFrame::Connected { playback } if self.phase == Phase::Authenticating => {
                self.phase = Phase::Connected;
                self.connected_once = true;
                self.deadline = None;
                self.slow_at = None;
                self.problem = None;
                self.failures = 0;
                self.cursor = self.cursor.max(playback.iter().map(|m| m.timestamp).max());
                out.push(Effect::Playback(playback));
                if self
                    .offline
                    .take()
                    .is_some_and(|since| at.saturating_sub(since) > Duration::from_secs(30))
                {
                    out.push(Effect::Notice(Code::MissedMessages));
                }
            }
            ServerFrame::Message(row) if self.phase == Phase::Connected => {
                self.cursor = self.cursor.max(Some(row.timestamp));
                out.push(Effect::Live(row));
            }
            ServerFrame::GameContextState { world, channels } if self.phase == Phase::Connected => {
                out.push(Effect::Context { world, channels });
            }
            _ => {}
        }
    }
}
