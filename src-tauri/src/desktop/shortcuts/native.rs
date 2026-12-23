use super::{Code, Event, Operation};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

type Dispatch = Arc<dyn Fn(Event) + Send + Sync>;
type Generations = Arc<Mutex<HashMap<u32, u64>>>;

fn apply(manager: &GlobalHotKeyManager, ids: &Generations, op: &Operation) -> Result<(), Code> {
    let key = op
        .key
        .replace("Return", "Enter")
        .parse::<HotKey>()
        .map_err(|_| Code::Invalid)?;
    let result = if op.register {
        manager.register(key)
    } else {
        manager.unregister(key)
    };
    result.map_err(|err| match err {
        global_hotkey::Error::AlreadyRegistered(_) => Code::Conflict,
        _ => Code::Native,
    })?;
    let mut ids = ids.lock().map_err(|_| Code::Native)?;
    if op.register {
        ids.insert(key.id(), op.generation);
    } else {
        ids.remove(&key.id());
    }
    Ok(())
}

fn listen(ids: Generations, dispatch: Dispatch) {
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        let id = ids.lock().ok().and_then(|map| map.get(&event.id).copied());
        if let Some(generation) = id {
            dispatch(Event::Input {
                generation,
                pressed: event.state == HotKeyState::Pressed,
            });
        }
    }));
}

#[cfg(target_os = "linux")]
pub struct Adapter(std::sync::mpsc::SyncSender<Operation>);

#[cfg(target_os = "linux")]
impl Adapter {
    pub fn new(app: tauri::AppHandle, dispatch: Dispatch) -> Result<Self, Code> {
        if std::env::var_os("DISPLAY").is_none_or(|display| display.is_empty()) {
            return Err(Code::Unavailable);
        }
        let (tx, rx) = std::sync::mpsc::sync_channel::<Operation>(1);
        let post: Dispatch = Arc::new(move |event| {
            let dispatch = dispatch.clone();
            if app.run_on_main_thread(move || dispatch(event)).is_err() {
                log::warn!("shortcut dispatch unavailable");
            }
        });
        std::thread::Builder::new()
            .name("desktop".into())
            .spawn(move || {
                let ids = Generations::default();
                listen(ids.clone(), post.clone());
                let manager = GlobalHotKeyManager::new().map_err(|_| Code::Unavailable);
                for op in rx {
                    let result = manager
                        .as_ref()
                        .map_err(|code| *code)
                        .and_then(|m| apply(m, &ids, &op));
                    post(Event::Completed(op.generation, result));
                }
            })
            .map_err(|_| Code::Unavailable)?;
        Ok(Self(tx))
    }

    pub fn submit(&self, op: Operation) -> Result<(), Code> {
        self.0.try_send(op).map_err(|_| Code::Unavailable)
    }
}

#[cfg(windows)]
pub struct Adapter {
    manager: GlobalHotKeyManager,
    ids: Generations,
    dispatch: Dispatch,
    main_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

#[cfg(windows)]
impl Adapter {
    pub fn new(app: tauri::AppHandle, dispatch: Dispatch) -> Result<Self, Code> {
        let manager = GlobalHotKeyManager::new().map_err(|_| Code::Unavailable)?;
        let ids = Generations::default();
        // global-hotkey reports Windows presses in the window procedure and releases on a worker.
        let send = dispatch.clone();
        listen(
            ids.clone(),
            Arc::new(move |event| {
                if matches!(event, Event::Input { pressed: true, .. }) {
                    send(event);
                } else {
                    let send = send.clone();
                    if app.run_on_main_thread(move || send(event)).is_err() {
                        log::warn!("shortcut release unavailable");
                    }
                }
            }),
        );
        Ok(Self {
            manager,
            ids,
            dispatch,
            main_thread: std::marker::PhantomData,
        })
    }

    pub fn submit(&self, op: Operation) -> Result<(), Code> {
        (self.dispatch)(Event::Completed(
            op.generation,
            apply(&self.manager, &self.ids, &op),
        ));
        Ok(())
    }
}
