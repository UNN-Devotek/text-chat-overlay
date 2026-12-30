use secrecy::SecretString;
use tauri::async_runtime::{self, JoinHandle};

use super::{App, Event, Poster};
use crate::{
    account::{
        self, Effect,
        sign_in::{Grant, Secrets},
    },
    bridge, chat,
    desktop::{callback::Listener, opener::Destination, picker::pick_game_folder},
    ids::Id,
    session,
    settings::{self, model::Setup},
    storage::{
        credentials,
        installations::{self, Roots},
    },
};

/// The sign-in page in the browser and the connection hand-over after it.
#[derive(Default)]
pub(super) struct SignIn {
    browser: Option<JoinHandle<()>>,
    keep_socket: bool,
}

impl App {
    pub(super) fn account(&mut self, event: account::Event) {
        let now = self.now();
        for effect in self.account.handle(now, event) {
            self.account_effect(effect);
        }
    }

    fn account_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Discover { tag, chosen, last } => {
                let game = self.game.clone();
                self.poster.work(move || {
                    let roots = Roots {
                        chosen,
                        last,
                        steam: installations::steam_roots(),
                    };
                    let installations = installations::discover(Some(&game), &roots);
                    for installation in &installations {
                        credentials::clean_up_mod(&installation.root);
                    }
                    Event::Account(account::Event::Discovered { tag, installations })
                });
            }
            Effect::PickFolder => {
                let poster = self.poster.clone();
                pick_game_folder(&self.handle, move |picked| {
                    poster.post(Event::Account(account::Event::Picked(picked)));
                });
            }
            Effect::Read { tag, root, service } => {
                let credential = self.profile.credential();
                self.poster.work(move || {
                    let service = service.then_some(credential.as_path());
                    let reading = credentials::read(service, root.as_deref());
                    Event::Account(account::Event::Read { tag, reading })
                });
            }
            Effect::Save { tag, job } => {
                let credential = self.profile.credential();
                let lock = self.credential_save.clone();
                self.poster.work(move || {
                    let _held = lock.lock();
                    let outcome = credentials::save(&credential, &job);
                    Event::Account(account::Event::Saved { tag, outcome })
                });
            }
            Effect::DeleteService { tag } => {
                let credential = self.profile.credential();
                self.poster.work(move || {
                    let deleted = credentials::delete_service(&credential);
                    Event::Account(account::Event::ServiceDeleted { tag, deleted })
                });
            }
            Effect::SaveSetup {
                game_directory,
                last_game_directory,
                active_account,
                signed_out,
                names,
            } => {
                let setup = Setup {
                    game_directory,
                    last_game_directory,
                    active_account,
                    signed_out,
                    names,
                    ..self.settings.settings().setup.clone()
                };
                self.event(Event::Settings(settings::Event::Setup(setup)));
            }
            Effect::Switched {
                generation,
                keep_socket,
            } => {
                self.account_generation = generation;
                self.sign_in.keep_socket = keep_socket;
                self.identify_chat();
                self.bridge(bridge::Event::AccountChanged);
            }
            Effect::Credential {
                generation,
                credential,
            } => {
                let keep_socket = std::mem::take(&mut self.sign_in.keep_socket);
                self.session(session::Event::Account {
                    generation,
                    credential,
                    keep_socket,
                });
                self.resume_socket();
            }
            Effect::StartSignIn { attempt, page } => {
                let task = browse(attempt, page, self.poster.clone());
                self.sign_in.browser = Some(async_runtime::spawn(task));
            }
            Effect::StopSignIn => {
                if let Some(browser) = self.sign_in.browser.take() {
                    browser.abort();
                }
                self.session(session::Event::Exchange(None));
                self.resume_socket();
            }
            Effect::Exchange { attempt, grant } => {
                self.sign_in.browser = None;
                self.session(session::Event::Exchange(Some(session::Exchange {
                    attempt,
                    code: grant.code,
                    code_verifier: grant.code_verifier,
                })));
            }
            Effect::Notice(code) => self.notice(code),
            Effect::Reply { request, result } => {
                if let Some(reply) = self.waiting.account.remove(&request) {
                    reply.send(result.map_err(Into::into));
                }
            }
            Effect::Quiesced => self.account_quiesced(),
        }
    }

    pub(super) fn identify_chat(&mut self) {
        self.chat(chat::Event::Account {
            generation: self.account_generation,
            active: self.account.is_selected(),
        });
        self.chat_settings = None;
        self.share_chat_settings();
    }

    pub(super) fn start_account(&self) {
        let written = [
            self.profile.credential(),
            settings::file(self.profile.root()),
        ];
        self.poster.work(move || {
            written.iter().for_each(|path| credentials::clean_up(path));
            Event::Account(account::Event::Started)
        });
    }
}

async fn browse(attempt: Id, page: &'static str, poster: Poster) {
    let secrets = Secrets::from_random(rand::random(), rand::random());
    let listener = Listener::bind().await.ok();
    let opened = match &listener {
        Some(listener) => open(secrets.url(page, listener.port())).await,
        None => false,
    };
    poster.post(Event::Account(account::Event::BrowserOpened {
        attempt,
        opened,
    }));
    if let Some(listener) = listener.filter(|_| opened) {
        let grant = wait(listener, secrets).await;
        poster.post(Event::Account(account::Event::BrowserReturned {
            attempt,
            grant,
        }));
    }
}

async fn open(address: String) -> bool {
    let open = move || Destination::new(&address).and_then(Destination::open);
    matches!(async_runtime::spawn_blocking(open).await, Ok(Ok(())))
}

async fn wait(listener: Listener, secrets: Secrets) -> Option<Grant> {
    let code: SecretString = listener.wait(secrets.state()).await?;
    Some(secrets.into_grant(code))
}
