use std::{collections::BTreeSet, sync::Arc};

use tauri::AppHandle;

use super::{App, Event, settings::Saved};
use crate::{
    desktop::shortcuts::{self, Availability, Effect, Foreground, Manager, native::Adapter},
    ipc::{
        request::Reply,
        types::{BindingOp, Code, InputContext},
    },
    lifecycle::{self, Shortcuts as Scope},
    settings::{
        self, bindings,
        model::{BindingTarget, Shortcuts},
    },
};

/// The answer to a binding command.
pub(super) struct Binding {
    reply: Reply<()>,
    saves: bool,
}

impl Binding {
    fn finish(self, app: &mut App, result: Result<(), crate::ipc::types::Fault>) {
        if self.saves && result.is_ok() {
            app.change(settings::Event::Flush, Saved::new(self.reply));
        } else {
            self.reply.send(result);
        }
    }
}

/// Runs on the main thread.
pub(super) fn adapter(app: AppHandle) -> Option<Adapter> {
    let adapter = Adapter::new(app, Arc::new(|event| super::post(Event::Shortcuts(event))));
    if adapter.is_err() {
        log::warn!("global shortcuts unavailable");
    }
    adapter.ok()
}

pub(super) fn manager(shortcuts: Shortcuts) -> Manager {
    let availability = availability(Scope::Off, &shortcuts);
    Manager::new(shortcuts, availability)
}

impl App {
    pub(super) fn binding(&mut self, op: BindingOp, reply: Reply<()>) {
        if self.waiting.binding.is_some() {
            reply.send(Err(Code::Busy.into()));
            return;
        }
        self.waiting.binding = Some(Binding {
            reply,
            saves: false,
        });
        self.shortcuts(shortcuts::Event::Binding(op));
    }

    pub(super) fn shortcuts(&mut self, event: shortcuts::Event) {
        let now = self.now();
        if let shortcuts::Event::Input { generation, pressed } = &event {
            eprintln!("TRACE {} input {generation} {pressed}", crate::trace());
        }
        if let shortcuts::Event::Availability(next) = &event {
            eprintln!("TRACE {} keys {:?}", crate::trace(), next.foreground);
        }
        for effect in self.shortcuts.handle(now, event) {
            self.shortcut_effect(effect);
        }
    }

    fn shortcut_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Apply(operation) => {
                eprintln!("TRACE {} apply {} {} {}", crate::trace(), operation.generation, operation.key, operation.register);
                let generation = operation.generation;
                let submitted = match &self.shortcut_adapter {
                    Some(adapter) => adapter.submit(operation),
                    None => Err(Code::Unavailable),
                };
                if let Err(code) = submitted {
                    let failed = shortcuts::Event::Completed(generation, Err(code));
                    super::post(Event::Shortcuts(failed));
                }
            }
            Effect::Fire(target) => {
                eprintln!("TRACE {} fire {target:?}", crate::trace());
                self.lifecycle(lifecycle::Event::Shortcut(target));
            }
            Effect::Save(binding) => {
                if let Some(waiting) = &mut self.waiting.binding {
                    waiting.saves = true;
                }
                self.event(Event::Settings(settings::Event::Binding(binding)));
            }
            Effect::Finished(result) => {
                if let Some(waiting) = self.waiting.binding.take() {
                    waiting.finish(self, result);
                }
            }
            // The page shows the status of each key.
            Effect::Failed(..) => log::warn!("shortcut registration failed"),
            Effect::Idle => {
                eprintln!("TRACE {} keys idle", crate::trace());
                self.shortcuts_idle()
            }
        }
    }

    pub(super) fn set_shortcut_scope(&mut self, scope: Scope) {
        self.shortcut_scope = scope;
        let availability = availability(scope, &self.settings.settings().shortcuts);
        self.shortcuts(shortcuts::Event::Availability(availability));
    }
}

fn availability(scope: Scope, shortcuts: &Shortcuts) -> Availability {
    let (foreground, tray) = match scope {
        Scope::Off => (Foreground::Other, true),
        Scope::Summon => (Foreground::Other, false),
        Scope::Game => (Foreground::Game, true),
        Scope::Overlay(_) => (Foreground::Overlay, true),
    };
    let reserved = match scope {
        Scope::Overlay(context) => reserved(context, shortcuts),
        _ => BTreeSet::new(),
    };
    Availability {
        foreground,
        tray,
        reserved,
    }
}

/// Bindings whose key the focused part of the page needs, with any modifier.
fn reserved(context: InputContext, shortcuts: &Shortcuts) -> BTreeSet<BindingTarget> {
    let keys: &[&str] = match context {
        InputContext::Normal | InputContext::Capture => &[],
        InputContext::Editor => &[
            "Home",
            "End",
            "Left",
            "Right",
            "Up",
            "Down",
            "Tab",
            "Return",
            "Backspace",
            "Delete",
        ],
        InputContext::Menu | InputContext::Picker => &[
            "Home",
            "End",
            "Left",
            "Right",
            "Up",
            "Down",
            "Tab",
            "Return",
            "Backspace",
            "Delete",
            "PageUp",
            "PageDown",
        ],
    };
    bindings::all(shortcuts)
        .filter(|(_, keybind)| {
            let key = keybind.rsplit('+').next().unwrap_or_default();
            keys.contains(&key)
        })
        .map(|(target, _)| target)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::model::Action;

    #[test]
    fn an_editor_keeps_its_caret_keys_but_not_the_channel_keys() {
        let shortcuts = Shortcuts::default();
        let editor = reserved(InputContext::Editor, &shortcuts);
        let kept = |action| editor.contains(&BindingTarget::Action(action));
        assert!(kept(Action::Settings) && kept(Action::Toggle) && kept(Action::ClickThrough));
        assert!(!kept(Action::NextChannel) && !kept(Action::Focus));
        assert!(reserved(InputContext::Normal, &shortcuts).is_empty());
        let menu = reserved(InputContext::Menu, &shortcuts);
        assert!(menu.contains(&BindingTarget::Action(Action::NextChannel)));
    }
}
