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
        let key = op
            .key
            .replace("Return", "Enter")
            .parse::<HotKey>()
            .map_err(|_| Code::Invalid)?;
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
