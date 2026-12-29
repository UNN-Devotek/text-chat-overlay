use super::{Code, Dispatch, Event, Operation};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};
use x11rb::{
    CURRENT_TIME,
    connection::Connection,
    errors::ReplyError,
    protocol::{
        ErrorKind, Event as Message,
        xkb::{self, BoolCtrl, ConnectionExt as _, PerClientFlag},
        xproto::{ConnectionExt, GrabMode, Keycode, Keysym, ModMask, Window},
    },
    rust_connection::RustConnection,
};

const HELD_POLL: Duration = Duration::from_millis(20);

pub struct Adapter {
    keyboard: Arc<Keyboard>,
    post: Dispatch,
}

impl Adapter {
    pub fn new(app: tauri::AppHandle, dispatch: Dispatch) -> Result<Self, Code> {
        let keyboard = Arc::new(Keyboard::connect().ok_or(Code::Unavailable)?);
        let post: Dispatch = Arc::new(move |event| {
            let dispatch = dispatch.clone();
            if app.run_on_main_thread(move || dispatch(event)).is_err() {
                log::warn!("shortcut dispatch unavailable");
            }
        });
        let (listener, send) = (keyboard.clone(), post.clone());
        std::thread::Builder::new()
            .name("shortcuts".into())
            .spawn(move || {
                let stopped = listener.listen(|generation| send(Event::Pressed(generation)));
                if stopped.is_err() {
                    log::warn!("shortcut listener stopped");
                }
            })
            .map_err(|_| Code::Unavailable)?;
        Ok(Self { keyboard, post })
    }

    pub fn submit(&self, op: Operation) {
        let (keyboard, post) = (self.keyboard.clone(), self.post.clone());
        tauri::async_runtime::spawn_blocking(move || {
            post(Event::Completed(op.generation, keyboard.apply(&op)));
        });
    }
}

struct Grab {
    code: Keycode,
    modifiers: ModMask,
    generation: u64,
}

struct Keyboard {
    connection: RustConnection,
    root: Window,
    grabs: Mutex<HashMap<String, Grab>>,
}

impl Keyboard {
    fn connect() -> Option<Self> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        // Without this flag every repeat of a held key also sends a release.
        let flag = PerClientFlag::DETECTABLE_AUTO_REPEAT;
        let none = BoolCtrl::default();
        connection.xkb_use_extension(1, 0).ok()?.reply().ok()?;
        connection
            .xkb_per_client_flags(xkb::ID::USE_CORE_KBD.into(), flag, flag, none, none, none)
            .ok()?
            .reply()
            .ok()?;
        Some(Self {
            connection,
            root,
            grabs: Mutex::default(),
        })
    }

    fn apply(&self, op: &Operation) -> Result<(), Code> {
        let mut grabs = self.grabs.lock().map_err(native)?;
        if op.register {
            let (symbol, modifiers) = chord(&op.key).ok_or(Code::Invalid)?;
            let code = self.keycode(symbol)?;
            // Two characters can share a key on another keyboard layout.
            if grabs
                .values()
                .any(|grab| (grab.code, grab.modifiers) == (code, modifiers))
            {
                return Err(Code::Conflict);
            }
            self.grab(code, modifiers)?;
            let generation = op.generation;
            grabs.insert(
                op.key.clone(),
                Grab {
                    code,
                    modifiers,
                    generation,
                },
            );
        } else if let Some(grab) = grabs.remove(&op.key) {
            self.ungrab(grab.code, grab.modifiers)?;
        }
        Ok(())
    }

    fn keycode(&self, symbol: Keysym) -> Result<Keycode, Code> {
        let setup = self.connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = self
            .connection
            .get_keyboard_mapping(first, last - first + 1)
            .map_err(native)?
            .reply()
            .map_err(native)?;
        let width = usize::from(mapping.keysyms_per_keycode);
        (0..width)
            .find_map(|level| {
                let mut symbols = mapping.keysyms.iter().skip(level).step_by(width);
                (first..=last).find(|_| symbols.next() == Some(&symbol))
            })
            .ok_or(Code::Unavailable)
    }

    fn grab(&self, code: Keycode, modifiers: ModMask) -> Result<(), Code> {
        for state in with_locks(modifiers) {
            let mode = GrabMode::ASYNC;
            let result = self
                .connection
                .grab_key(false, self.root, state, code, mode, mode)
                .map_err(native)?
                .check();
            if let Err(error) = result {
                self.ungrab(code, modifiers)?;
                return Err(match error {
                    ReplyError::X11Error(e) if e.error_kind == ErrorKind::Access => Code::Conflict,
                    _ => Code::Native,
                });
            }
        }
        Ok(())
    }

    fn ungrab(&self, code: Keycode, modifiers: ModMask) -> Result<(), Code> {
        for state in with_locks(modifiers) {
            self.connection
                .ungrab_key(code, self.root, state)
                .map_err(native)?
                .check()
                .map_err(native)?;
        }
        Ok(())
    }

    /// Reports each press once. XWayland sends no release when the focus moves while a key is
    /// held. The key state of the server then ends the press and the grab that it activated.
    fn listen(&self, pressed: impl Fn(u64)) -> Result<(), ReplyError> {
        let mut held = BTreeSet::<Keycode>::new();
        loop {
            let message = if held.is_empty() {
                Some(self.connection.wait_for_event()?)
            } else {
                self.connection.poll_for_event()?
            };
            match message {
                Some(Message::KeyPress(event)) => {
                    if held.insert(event.detail)
                        && let Some(generation) = self.generation(event.detail, event.state.into())
                    {
                        pressed(generation);
                    }
                }
                Some(Message::KeyRelease(event)) => {
                    held.remove(&event.detail);
                }
                Some(_) => {}
                None => {
                    std::thread::sleep(HELD_POLL);
                    let down = self.connection.query_keymap()?.reply()?.keys;
                    held.retain(|code| down[usize::from(code / 8)] & (1 << (code % 8)) != 0);
                    if held.is_empty() {
                        self.connection.ungrab_keyboard(CURRENT_TIME)?.check()?;
                    }
                }
            }
        }
    }

    fn generation(&self, code: Keycode, state: u16) -> Option<u64> {
        let state = state & u16::from(ModMask::CONTROL | ModMask::M1 | ModMask::SHIFT);
        let grabs = self.grabs.lock().ok()?;
        grabs
            .values()
            .find(|grab| grab.code == code && u16::from(grab.modifiers) == state)
            .map(|grab| grab.generation)
    }
}

fn native<E>(_: E) -> Code {
    Code::Native
}

/// X11 matches modifiers exactly, so Caps Lock and Num Lock need grabs of their own.
fn with_locks(modifiers: ModMask) -> [ModMask; 4] {
    let (caps, num) = (ModMask::LOCK, ModMask::M2);
    [
        modifiers,
        modifiers | caps,
        modifiers | num,
        modifiers | caps | num,
    ]
}

fn chord(key: &str) -> Option<(Keysym, ModMask)> {
    let mut modifiers = ModMask::default();
    let mut name = key;
    for (prefix, mask) in [
        ("CommandOrControl+", ModMask::CONTROL),
        ("Alt+", ModMask::M1),
        ("Shift+", ModMask::SHIFT),
    ] {
        if let Some(rest) = name.strip_prefix(prefix) {
            modifiers |= mask;
            name = rest;
        }
    }
    let symbol = match name {
        "Space" => 0x0020,
        "Backspace" => 0xff08,
        "Tab" => 0xff09,
        "Return" => 0xff0d,
        "Home" => 0xff50,
        "Left" => 0xff51,
        "Up" => 0xff52,
        "Right" => 0xff53,
        "Down" => 0xff54,
        "PageUp" => 0xff55,
        "PageDown" => 0xff56,
        "End" => 0xff57,
        "PrintScreen" => 0xff61,
        "Insert" => 0xff63,
        "Delete" => 0xffff,
        "NumpadEnter" => 0xff8d,
        "NumpadMultiply" => 0xffaa,
        "NumpadAdd" => 0xffab,
        "NumpadSubtract" => 0xffad,
        "NumpadDecimal" => 0xffae,
        "NumpadDivide" => 0xffaf,
        _ => match name.as_bytes() {
            [character] => character.to_ascii_lowercase().into(),
            _ => match name.strip_prefix("Numpad") {
                Some(digit) => 0xffb0 + digit.parse::<Keysym>().ok()?,
                None => 0xffbd + name.strip_prefix('F')?.parse::<Keysym>().ok()?,
            },
        },
    };
    Some((symbol, modifiers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        desktop::shortcuts::BindingTarget,
        settings::{bindings, model::Action},
    };
    use std::sync::mpsc::{Receiver, channel};
    use x11rb::protocol::{
        xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT},
        xtest::ConnectionExt as _,
    };

    #[test]
    fn every_bindable_key_has_a_symbol() {
        let functions = (1..=24).map(|n| format!("F{n}"));
        for key in bindings::NAMED
            .iter()
            .map(|n| n.to_string())
            .chain(functions)
        {
            assert!(chord(&key).is_some_and(|(symbol, _)| symbol != 0), "{key}");
        }
        assert_eq!(chord("F24"), Some((0xffd5, ModMask::default())));
        let modifiers = ModMask::CONTROL | ModMask::SHIFT;
        assert_eq!(chord("CommandOrControl+Shift+A"), Some((0x61, modifiers)),);
        assert_eq!(chord("Alt+="), Some((0x3d, ModMask::M1)));
    }

    fn operation(key: &str, generation: u64, register: bool) -> Operation {
        Operation {
            generation,
            action: BindingTarget::Action(Action::Focus),
            key: key.into(),
            register,
        }
    }

    fn listen(keyboard: &Arc<Keyboard>) -> Receiver<u64> {
        let (sender, presses) = channel();
        let listener = keyboard.clone();
        std::thread::spawn(move || listener.listen(|generation| sender.send(generation).unwrap()));
        presses
    }

    #[test]
    #[ignore = "needs an X server of its own"]
    fn a_grab_reports_each_press_once_and_refuses_a_second_owner() {
        const WAIT: Duration = Duration::from_millis(1_500);
        let keyboard = Arc::new(Keyboard::connect().unwrap());
        let other = Keyboard::connect().unwrap();
        let presses = listen(&keyboard);
        let fake = |key: &str, kind| {
            let code = other.keycode(chord(key).unwrap().0).unwrap();
            other
                .connection
                .xtest_fake_input(kind, code, CURRENT_TIME, other.root, 0, 0, 0)
                .unwrap()
                .check()
                .unwrap();
        };

        keyboard.apply(&operation("Insert", 7, true)).unwrap();
        assert_eq!(
            other.apply(&operation("Insert", 1, true)),
            Err(Code::Conflict)
        );

        fake("Insert", KEY_PRESS_EVENT);
        assert_eq!(presses.recv_timeout(WAIT), Ok(7));
        assert!(presses.recv_timeout(WAIT).is_err(), "a repeat was reported");
        fake("Insert", KEY_RELEASE_EVENT);
        fake("Insert", KEY_PRESS_EVENT);
        assert_eq!(presses.recv_timeout(WAIT), Ok(7));
        fake("Insert", KEY_RELEASE_EVENT);

        keyboard.apply(&operation("Insert", 8, false)).unwrap();
        other.apply(&operation("Insert", 2, true)).unwrap();
        fake("Insert", KEY_PRESS_EVENT);
        assert!(presses.recv_timeout(WAIT).is_err());
        fake("Insert", KEY_RELEASE_EVENT);
    }
}
