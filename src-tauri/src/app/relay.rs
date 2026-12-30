use std::collections::VecDeque;

use tauri::async_runtime;
use tokio::sync::{mpsc, oneshot};

use super::{App, Event, Poster};
use crate::{
    account, bridge, chat,
    ids::Id,
    ipc::types::Code,
    relay::{
        transport::{self, Connection, Failure, Output, WriteResult},
        wire::{ClientFrame, OutgoingMessage},
    },
    session::{self, Effect},
};

#[derive(Default)]
pub(super) struct Link {
    connection: Option<Connection>,
    /// False until the transport reported `Closed`.
    open: bool,
    /// The chat operation of each accepted write, in write order.
    writes: VecDeque<Option<Id>>,
    /// After a sign-in the output waits, because the account switch clears the chat.
    paused: bool,
    waiting: Option<(Output, Handled)>,
}

/// Dropping it lets the connection deliver its next output.
pub(super) type Handled = oneshot::Sender<()>;

impl Link {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    fn write(&mut self, frame: ClientFrame, operation: Option<Id>) -> Result<(), Code> {
        let connection = self.connection.as_ref().ok_or(Code::Unwritten)?;
        connection.write(frame).map_err(|failure| match failure {
            Failure::Overload => Code::Busy,
            _ => Code::Unwritten,
        })?;
        self.writes.push_back(operation);
        Ok(())
    }
}

impl App {
    pub(super) fn session(&mut self, event: session::Event) {
        let before = self.session.can_send();
        let phase = self.session.projection().phase;
        let now = self.now();
        let effects = self.session.handle(now, event);
        let current = self.session.projection().phase;
        if current != phase {
            log::info!(phase:? = current; "connection changed");
        }
        if let Some(socket) = before
            && self.session.can_send() != before
        {
            self.connection_lost(socket);
        }
        for effect in effects {
            self.session_effect(effect);
        }
    }

    fn session_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Open(generation) => {
                let (connection, outputs, task) = Connection::open(generation);
                self.link = Link {
                    connection: Some(connection),
                    open: true,
                    ..Link::default()
                };
                async_runtime::spawn(task);
                async_runtime::spawn(forward(outputs, self.poster.clone()));
                self.account(account::Event::CredentialNeeded);
            }
            Effect::Close => {
                if let Some(connection) = self.link.connection.take() {
                    connection.close();
                }
            }
            Effect::Authenticate(frame) => {
                if self.link.write(frame, None).is_err() {
                    log::warn!("authentication not written");
                }
            }
            Effect::Rejected(generation, credential, code) => {
                log::info!(kind:? = code; "sign-in rejected");
                self.account(account::Event::Rejected {
                    generation,
                    credential,
                    code,
                });
            }
            Effect::Renew(generation, credential) => self.account(account::Event::Renewed {
                generation,
                credential,
            }),
            Effect::SignedIn {
                attempt,
                credential,
            } => {
                self.link.paused = true;
                self.account(account::Event::SignedIn {
                    attempt,
                    credential,
                });
            }
            Effect::ExchangeFailed { attempt } => {
                self.account(account::Event::ExchangeFailed { attempt });
            }
            Effect::Playback(playback) => {
                let Some(socket) = self.session.can_send() else {
                    return;
                };
                self.chat(chat::Event::Connected {
                    account: self.account_generation,
                    socket,
                    own_name: self.session.own_name().map(str::to_owned),
                    playback,
                });
                self.bridge(bridge::Event::Connected {
                    socket,
                    random: rand::random(),
                });
            }
            Effect::Live(message) => {
                if let Some(socket) = self.session.can_send() {
                    self.chat(chat::Event::Live { socket, message });
                }
            }
            Effect::Schedule(schedule) => self.bridge(bridge::Event::Schedule(schedule)),
            Effect::Notice(code) => self.notice(code),
        }
    }

    pub(super) fn resume_socket(&mut self) {
        self.link.paused = false;
        if let Some((output, handled)) = self.link.waiting.take() {
            self.socket(output, handled);
        }
    }

    pub(super) fn socket(&mut self, output: Output, handled: Handled) {
        if self.link.paused {
            self.link.waiting = Some((output, handled));
            return;
        }
        let written = match output.event {
            transport::Event::Write(result) => {
                let operation = self.link.writes.pop_front().flatten();
                operation.map(|operation| (operation, outcome(result)))
            }
            transport::Event::Closed(reason) => {
                log::info!(error:? = reason; "connection closed");
                self.link.connection = None;
                self.link.open = false;
                None
            }
            _ => None,
        };
        let random = rand::random();
        self.session(session::Event::Socket { output, random });
        if let Some((operation, result)) = written {
            self.chat(chat::Event::Completed { operation, result });
        }
    }

    pub(super) fn write_chat(&mut self, socket: Id, operation: Id, message: OutgoingMessage) {
        let players = self.bridge.players(self.now(), message.channel);
        let written = self
            .session
            .message(message, players)
            .and_then(|(current, frame)| match current == socket {
                true => self.link.write(frame, Some(operation)),
                false => Err(Code::Unwritten),
            });
        if let Err(code) = written {
            super::post(Event::Chat(chat::Event::Completed {
                operation,
                result: Err(code),
            }));
        }
    }

    pub(super) fn write_place(&mut self, frame: ClientFrame) {
        if self.link.write(frame, None).is_err() {
            log::warn!("place of the player not written");
        }
    }

    fn connection_lost(&mut self, socket: Id) {
        self.bridge(bridge::Event::Disconnected(socket));
        self.chat(chat::Event::Lost { socket });
    }
}

fn outcome(result: WriteResult) -> Result<(), Code> {
    match result {
        WriteResult::Written => Ok(()),
        WriteResult::Unwritten => Err(Code::Unwritten),
        WriteResult::TooLarge => Err(Code::TooLong),
        WriteResult::Uncertain => Err(Code::Uncertain),
    }
}

/// Waits for the main thread after each output, so that a full queue slows the transport down.
async fn forward(mut outputs: mpsc::Receiver<Output>, poster: Poster) {
    while let Some(output) = outputs.recv().await {
        let (handled, done) = oneshot::channel();
        poster.post(Event::Socket(output, handled));
        let _ = done.await;
    }
}
