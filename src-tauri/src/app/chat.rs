use super::{App, Event, commands::Opened};
use crate::{
    chat::{self, Effect},
    ids::Channel,
    ipc::{
        request::Reply,
        types::{Code, Draft, DraftEdit, Fault, Navigation, Submission, Submit, UpdateBody, View},
    },
    lifecycle,
    settings::{
        self,
        model::{Action, Layout, Notifications},
    },
    window,
};

/// The settings that chat received last.
pub(super) type Applied = Option<(Layout, Notifications, bool)>;

impl App {
    pub(super) fn chat(&mut self, event: chat::Event) {
        let now = self.now();
        for effect in self.chat.handle(now, event) {
            self.chat_effect(effect);
        }
    }

    fn chat_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Snapshot => self.snapshot(),
            Effect::Update(body) => match *body {
                UpdateBody::Action { value } => self.act(value),
                body => self.stream.send(body),
            },
            Effect::Submitted(result) => {
                if let Some(reply) = self.waiting.submission.take() {
                    reply.send(result.map_err(Into::into));
                }
            }
            Effect::Write {
                socket,
                operation,
                message,
            } => self.write_chat(socket, operation, message),
            Effect::Open { operation, target } => match chat::page(&target) {
                Some(address) => self.open(address, Opened::Chat(operation)),
                None => complete(operation, Err(Code::Invalid)),
            },
            Effect::Hide { operation } => {
                self.lifecycle(lifecycle::Event::Hide);
                complete(operation, Ok(()));
            }
            Effect::ReturnFocus => self.window(window::Event::ReturnFocus),
            Effect::AutoAppear => self.lifecycle(lifecycle::Event::Mention),
            Effect::Save(navigation) => {
                if let Err(fault) = self.save_navigation(navigation) {
                    log::warn!(error:? = fault.code; "navigation not saved");
                }
            }
            // The page raises alerts from their rows.
            Effect::Alert(_) | Effect::Edited(_) | Effect::InvalidNavigation => {}
        }
    }

    fn save_navigation(&mut self, navigation: Navigation) -> Result<(), Fault> {
        let event = match navigation {
            Navigation::Ignore { sender } => settings::Event::Ignore {
                sender,
                ignored: true,
            },
            Navigation::Unignore { sender } => settings::Event::Ignore {
                sender,
                ignored: false,
            },
            Navigation::Recent { emoji } => settings::Event::Recent(emoji),
            Navigation::Select { .. } | Navigation::Jump { .. } | Navigation::Dismiss { .. } => {
                return Ok(());
            }
        };
        self.settings(event)
    }

    pub(super) fn navigate(&mut self, navigation: Navigation, reply: Reply<()>) {
        let now = self.now();
        let effects = self.chat.handle(now, chat::Event::Navigate(navigation));
        let is_valid = !effects
            .iter()
            .any(|effect| matches!(effect, Effect::InvalidNavigation));
        let mut result = is_valid.then_some(()).ok_or(Code::Invalid.into());
        for effect in effects {
            match effect {
                Effect::Save(navigation) if !matches!(navigation, Navigation::Recent { .. }) => {
                    result = result.and(self.save_navigation(navigation));
                }
                effect => self.chat_effect(effect),
            }
        }
        reply.send(result);
    }

    pub(super) fn edit_draft(&mut self, edit: DraftEdit, reply: Reply<Draft>) {
        let now = self.now();
        let mut reply = Some(reply);
        for effect in self.chat.handle(now, chat::Event::Edit(edit)) {
            match effect {
                Effect::Edited(result) => {
                    if let Some(reply) = reply.take() {
                        reply.send(result.map_err(Into::into));
                    }
                }
                effect => self.chat_effect(effect),
            }
        }
    }

    /// An answer in the same step belongs to this command, even while an older one still waits.
    pub(super) fn submit(&mut self, submit: Submit, reply: Reply<Submission>) {
        let now = self.now();
        let mut reply = Some(reply);
        for effect in self.chat.handle(now, chat::Event::Submit(submit)) {
            match effect {
                Effect::Submitted(result) if reply.is_some() => {
                    if let Some(reply) = reply.take() {
                        reply.send(result.map_err(Into::into));
                    }
                }
                effect => self.chat_effect(effect),
            }
        }
        if reply.is_some() {
            self.waiting.submission = reply;
        }
    }

    pub(super) fn navigate_by_key(&mut self, action: Action) {
        self.chat(match action {
            Action::NextChannel => chat::Event::Cycle { backward: false },
            Action::PrevChannel => chat::Event::Cycle { backward: true },
            Action::GoGlobal => chat::Event::Global,
            Action::ClanChat => chat::Event::Navigate(Navigation::Select {
                view: View::Channel { id: Channel::Clan },
            }),
            Action::Focus | Action::Toggle | Action::Settings | Action::ClickThrough => return,
        });
    }

    pub(super) fn share_chat_settings(&mut self) {
        let settings = self.settings.settings();
        let layout = settings
            .setup
            .active_account
            .filter(|_| !settings.setup.signed_out)
            .and_then(|account| settings.accounts.get(&account.id))
            .cloned()
            .unwrap_or_default();
        let dots = settings.appearance.show_unread_dots;
        let wanted = (layout, settings.notifications.clone(), dots);
        if self.chat_settings.as_ref() == Some(&wanted) {
            return;
        }
        let (layout, notifications, dots) = wanted.clone();
        self.chat_settings = Some(wanted);
        self.chat(chat::Event::Settings {
            layout: Box::new(layout),
            notifications,
            dots,
        });
    }
}

/// Queued, because chat must finish the step that started the operation first.
fn complete(operation: crate::ids::Id, result: Result<(), Code>) {
    super::post(Event::Chat(chat::Event::Completed { operation, result }));
}
