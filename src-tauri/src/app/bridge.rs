use tauri::Manager;

use super::{App, Event};
use crate::{
    account,
    bridge::{self, Effect, Fallback, Reading, Snapshot, install},
    chat,
    ids::{Channel, Id, player_name},
    ipc::{
        request::Reply,
        types::{BridgeMod, BridgeModOp, Code},
    },
    relay::wire::ClientFrame,
    storage::installations::{self, Roots},
};

#[derive(Default)]
pub(super) struct View {
    snapshot: Option<Snapshot>,
    shared: Shared,
}

/// What chat knows of the bridge.
#[derive(Clone, Default, PartialEq)]
struct Shared {
    socket: Option<Id>,
    own_name: Option<String>,
    names: Vec<String>,
    sendable: Vec<Channel>,
}

impl App {
    pub(super) fn bridge(&mut self, event: bridge::Event) {
        if matches!(event, bridge::Event::AccountChanged) {
            self.bridge_view.shared = Shared::default();
        }
        let now = self.now();
        for effect in self.bridge.handle(now, event) {
            self.bridge_effect(effect);
        }
        self.share_bridge();
        self.release_held_chat();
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
            Effect::Read(id, candidates) => {
                let clock = self.clock;
                self.poster.work(move || {
                    let read = |candidate| Reading {
                        started: clock.now().mono,
                        export: bridge::read(candidate),
                    };
                    Event::Bridge(bridge::Event::Read(
                        id,
                        candidates.iter().map(read).collect(),
                    ))
                });
            }
            Effect::Updated { snapshot, .. } => {
                if let Some(id) = snapshot.own_id
                    && let Some(name) = player_name(&snapshot.own_name)
                {
                    self.account(account::Event::Named { id, name });
                }
                self.bridge_view.snapshot = Some(snapshot);
            }
            Effect::Cleared => self.bridge_view.snapshot = None,
            Effect::Context {
                socket, context, ..
            } => {
                if self.session.can_send() == Some(socket) {
                    self.write_context(ClientFrame::GameContext(context));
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
        let snapshot = self.bridge_view.snapshot.as_ref();
        let wanted = Shared {
            socket: self.session.can_send(),
            own_name: snapshot.map(|snapshot| snapshot.own_name.clone()),
            names: snapshot.map_or_else(Vec::new, |snapshot| snapshot.server.clone()),
            sendable: self.bridge.projection(self.now()).sendable,
        };
        if wanted == self.bridge_view.shared {
            return;
        }
        self.bridge_view.shared = wanted.clone();
        self.chat(chat::Event::Bridge {
            socket: wanted.socket,
            own_name: wanted.own_name,
            names: wanted.names,
            sendable: wanted.sendable,
        });
    }
}
