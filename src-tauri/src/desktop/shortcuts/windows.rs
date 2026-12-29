use super::{Code, Dispatch, Event, Operation};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use std::{
    collections::HashMap,
    marker::PhantomData,
    rc::Rc,
    sync::{Arc, Mutex},
};

pub struct Adapter {
    manager: GlobalHotKeyManager,
    generations: Arc<Mutex<HashMap<u32, u64>>>,
    dispatch: Dispatch,
    main_thread: PhantomData<Rc<()>>,
}

impl Adapter {
    pub fn new(_app: tauri::AppHandle, dispatch: Dispatch) -> Result<Self, Code> {
        let manager = GlobalHotKeyManager::new().map_err(|_| Code::Unavailable)?;
        let generations = Arc::<Mutex<HashMap<u32, u64>>>::default();
        let (known, send) = (generations.clone(), dispatch.clone());
        // global-hotkey reports presses without repeats, in the window procedure of this thread.
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            let generation = known
                .lock()
                .ok()
                .and_then(|ids| ids.get(&event.id).copied());
            if event.state == HotKeyState::Pressed
                && let Some(generation) = generation
            {
                send(Event::Pressed(generation));
            }
        }));
        Ok(Self {
            manager,
            generations,
            dispatch,
            main_thread: PhantomData,
        })
    }

    pub fn submit(&self, op: Operation) {
        (self.dispatch)(Event::Completed(op.generation, self.apply(&op)));
    }

    fn apply(&self, op: &Operation) -> Result<(), Code> {
        let key = hotkey(&op.key).ok_or(Code::Invalid)?;
        let result = if op.register {
            self.manager.register(key)
        } else {
            self.manager.unregister(key)
        };
        result.map_err(|err| match err {
            global_hotkey::Error::AlreadyRegistered(_) => Code::Conflict,
            _ => Code::Native,
        })?;
        let mut generations = self.generations.lock().map_err(|_| Code::Native)?;
        if op.register {
            generations.insert(key.id(), op.generation);
        } else {
            generations.remove(&key.id());
        }
        Ok(())
    }
}

fn hotkey(key: &str) -> Option<HotKey> {
    key.replace("Return", "Enter").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::bindings;
    use std::{
        sync::mpsc::channel,
        time::{Duration, Instant},
    };
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
            SendInput, VIRTUAL_KEY, VK_ADD, VK_F9, VK_SHIFT,
        },
        WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW},
    };

    fn press(keys: &[VIRTUAL_KEY]) {
        let input = |key: &VIRTUAL_KEY, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: *key,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let down = keys
            .iter()
            .map(|key| input(key, KEYBD_EVENT_FLAGS::default()));
        let up = keys.iter().rev().map(|key| input(key, KEYEVENTF_KEYUP));
        let inputs = down.chain(up).collect::<Vec<_>>();
        // SAFETY: Each entry is an initialized keyboard input, and the size is that of `INPUT`.
        let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
        assert_eq!(sent as usize, inputs.len());
    }

    /// Controller mappers send keys this way.
    #[test]
    fn every_bindable_key_registers_and_injected_keys_fire() {
        let manager = GlobalHotKeyManager::new().unwrap();
        let characters = (b'!'..=b'~').map(|character| char::from(character).to_string());
        // F12 belongs to the debugger.
        let functions = (1..=24).filter(|n| *n != 12).map(|n| format!("F{n}"));
        for key in bindings::NAMED
            .iter()
            .map(|name| name.to_string())
            .chain(functions)
            .chain(characters)
        {
            let key = bindings::canonical(&key).unwrap();
            let hotkey = hotkey(&key).unwrap_or_else(|| panic!("{key} is not a hotkey"));
            match manager.register(hotkey) {
                Ok(()) => manager.unregister(hotkey).unwrap(),
                Err(global_hotkey::Error::AlreadyRegistered(_)) => {}
                Err(error) => panic!("{key}: {error}"),
            }
        }

        let (sender, presses) = channel();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                sender.send(event.id).unwrap();
            }
        }));
        for (key, codes) in [
            ("NumpadAdd", &[VK_ADD][..]),
            ("Shift+F9", &[VK_SHIFT, VK_F9]),
        ] {
            let hotkey = hotkey(key).unwrap();
            manager.register(hotkey).unwrap();
            press(codes);
            let end = Instant::now() + Duration::from_secs(5);
            let fired = loop {
                let mut message = MSG::default();
                // SAFETY: `message` outlives both calls, and the window belongs to this thread.
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&message) };
                }
                if let Ok(id) = presses.try_recv() {
                    break Some(id);
                }
                if Instant::now() > end {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            assert_eq!(fired, Some(hotkey.id()), "{key} did not fire");
            manager.unregister(hotkey).unwrap();
        }
    }
}
