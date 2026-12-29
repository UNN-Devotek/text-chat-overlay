use tauri::Manager;

use super::{App, Event};
use crate::{
    account,
    bridge::{self, Effect, Fallback, install},
    chat,
    ids::{Channel, Id},
    ipc::{
        request::Reply,
        types::{BridgeMod, BridgeModOp, Code},
    },
    storage::installations::{self, Roots},
};

/// What chat knows of the bridge.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Shared {
    socket: Option<Id>,
    own_name: Option<String>,
    sendable: Vec<Channel>,
}

impl App {
    pub(super) fn bridge(&mut self, event: bridge::Event) {
        if matches!(event, bridge::Event::AccountChanged) {
            self.bridge_shared = Shared::default();
        }
        let now = self.now();
        for effect in self.bridge.handle(now, event) {
            self.bridge_effect(effect);
        }
        self.log_bridge();
        self.share_bridge();
    }

    fn log_bridge(&mut self) {
        let now = self.now();
        let projection = self.bridge.projection(now);
        let has_world = self.bridge.snapshot(now).is_some_and(|s| s.world.is_some());
        let current = Some((projection.status, has_world));
        if current != self.bridge_logged {
            self.bridge_logged = current;
            log::info!(
                phase:? = projection.status, world = has_world, players = projection.count;
                "bridge changed"
            );
        }
    }

    fn bridge_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Discover(id) => {
                let game = self.game.clone();
                let chosen = self.settings.settings().setup.game_directory.clone();
                let app = self.handle.clone();
                self.poster.work(move || {
                    let steam = installations::steam_roots();
                    let roots = Roots {
                        chosen,
                        steam,
                        last: None,
                    };
                    let installs = installations::discover(Some(&game), &roots);
                    let paths = app.path();
                    let (documents, local) =
                        (paths.document_dir().ok(), paths.local_data_dir().ok());
                    let libraries = installations::steam_libraries(&roots.steam);
                    let fallback = if cfg!(windows) {
                        Fallback::Windows {
                            documents: documents.as_deref(),
                            local: local.as_deref(),
                        }
                    } else {
                        Fallback::Proton {
                            libraries: &libraries,
                        }
                    };
                    let found = bridge::discover(&installs, fallback);
                    Event::Bridge(bridge::Event::Discovered(id, found))
                });
            }
            Effect::Read(id, paths) => {
                self.poster.work(move || {
                    let exports = paths.iter().map(|path| bridge::read(path)).collect();
                    Event::Bridge(bridge::Event::Read(id, exports))
                });
            }
            Effect::Named { id, name } => self.account(account::Event::Named { id, name }),
            Effect::Send(socket, frame) => {
                if self.session.can_send() == Some(socket) {
                    self.write_place(frame);
                }
            }
        }
    }

    pub(super) fn bridge_mod(&mut self, op: BridgeModOp, reply: Reply<BridgeMod>) {
        if op != BridgeModOp::Check && !self.game.pids.is_empty() {
            return reply.send(Err(Code::GameRunning.into()));
        }
        let Some(game) = self.account.installation().cloned() else {
            return reply.send(Err(Code::Unavailable.into()));
        };
        let request = self.next_id();
        self.waiting.bridge_mod.insert(request, reply);
        let app = self.handle.clone();
        self.poster.work(move || {
            let documents = match cfg!(windows) {
                true => app.path().document_dir().ok(),
                false => None,
            };
            let result = install::run(op, &game, documents.as_deref());
            Event::BridgeMod(request, result.map_err(Into::into))
        });
    }

    pub(super) fn bridge_mod_done(&mut self, request: Id, result: Result<BridgeMod, Code>) {
        if let Some(reply) = self.waiting.bridge_mod.remove(&request) {
            reply.send(result.map_err(Into::into));
        }
    }

    /// Chat clears its copy when a connection or an account ends, so a new socket sends it again.
    fn share_bridge(&mut self) {
        let now = self.now();
        let wanted = Shared {
            socket: self.session.can_send(),
            own_name: self.bridge.snapshot(now).map(|snapshot| snapshot.own_name),
            sendable: self.bridge.projection(now).sendable,
        };
        if wanted == self.bridge_shared {
            return;
        }
        self.bridge_shared = wanted.clone();
        self.chat(chat::Event::Bridge {
            socket: wanted.socket,
            own_name: wanted.own_name,
            sendable: wanted.sendable,
        });
    }
}
