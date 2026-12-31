//! Owns every reducer and native handle on the main thread and runs their effects.

mod account;
mod bridge;
mod chat;
mod commands;
mod integration;
mod keys;
mod native;
mod profile;
mod relay;
mod samplers;
mod settings;
mod shutdown;
mod startup;
mod surface;

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use tauri::{AppHandle, async_runtime};
use tokio::sync::{oneshot, watch};

use crate::{
    desktop::{
        shortcuts::{self, Adapter},
        tray,
    },
    ids::{Id, Now},
    ipc::{
        request::{Reply, Request},
        stream::Stream,
        types::{BridgeMode, BridgeStatus, Build, Code, State, Submission, UiAction, UpdateBody},
    },
    lifecycle::{Lifecycle, Shortcuts as Scope},
    platform::{DetectionError, GameSample, Owner, WindowError},
    settings::{
        Store,
        model::{Bounds, Shortcuts},
    },
    window::Window,
};
use native::{Desktop, Session, Surface};
use profile::Profile;
use shutdown::Closing;
pub use startup::run;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<Input>> = const { RefCell::new(VecDeque::new()) };
}

enum Input {
    Request(Option<Id>, Request),
    Event(Event),
}

enum Event {
    Started,
    /// The system woke from sleep.
    Resumed,
    Tick,
    Lifecycle(crate::lifecycle::Event),
    Window(crate::window::Event),
    Surface(native::Event),
    Account(crate::account::Event),
    Settings(crate::settings::Event),
    Bridge(crate::bridge::Event),
    BridgeMode(Id, Result<BridgeMode, Code>),
    Chat(crate::chat::Event),
    Shortcuts(shortcuts::Event),
    Tray(tray::Action),
    Socket(crate::relay::transport::Output, relay::Handled),
    Game(Result<GameSample, DetectionError>),
    Foreground(Result<Owner, WindowError>),
    LinkOpened(commands::Opened, Result<(), Code>),
    LoginApplied(Result<Option<bool>, Code>),
    #[cfg(target_os = "linux")]
    CursorInspected {
        missing: bool,
    },
    #[cfg(target_os = "linux")]
    CursorRepaired(&'static str),
    /// A newer release with this version exists.
    Update(String),
    DesktopRestored,
    /// The event loop has ended.
    Exiting,
}

pub fn request(generation: Option<Id>, request: Request) {
    enter(Input::Request(generation, request));
}

fn post(event: Event) {
    enter(Input::Event(event));
}

/// Native calls can call back before they return. Such input waits for the outer call.
fn enter(input: Input) {
    QUEUE.with_borrow_mut(|queue| queue.push_back(input));
    let next = || QUEUE.with_borrow_mut(VecDeque::pop_front);
    APP.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(app) = slot.as_mut() else {
            return;
        };
        while let Some(input) = next() {
            app.apply(input);
            while let Some(input) = next() {
                app.apply(input);
            }
            app.settle();
        }
    });
}

#[derive(Clone, Copy)]
struct Clock(Instant);

impl Clock {
    fn now(self) -> Now {
        let unix = SystemTime::now().duration_since(UNIX_EPOCH);
        Now {
            mono: self.0.elapsed(),
            unix_ms: unix.map_or(0, |time| time.as_millis() as i64),
        }
    }
}

/// Sends events to the main thread from any thread.
#[derive(Clone)]
struct Poster(AppHandle);

impl Poster {
    fn post(&self, event: Event) {
        if self.0.run_on_main_thread(move || post(event)).is_err() {
            log::warn!("event loop unavailable");
        }
    }

    /// Returns after the main thread handled the event. False once the event loop has ended.
    async fn deliver(&self, event: Event) -> bool {
        let (done, handled) = oneshot::channel();
        let posted = self.0.run_on_main_thread(move || {
            post(event);
            let _ = done.send(());
        });
        posted.is_ok() && handled.await.is_ok()
    }

    fn work(&self, job: impl FnOnce() -> Event + Send + 'static) {
        let poster = self.clone();
        async_runtime::spawn_blocking(move || poster.post(job()));
    }
}

/// Commands that answer later. Dropping them answers `closing`.
#[derive(Default)]
struct Waiting {
    account: HashMap<Id, Reply<()>>,
    bridge_mode: HashMap<Id, Reply<BridgeMode>>,
    saved: Vec<settings::Saved>,
    submission: Option<Reply<Submission>>,
    sizes: VecDeque<Reply<Option<Bounds>>>,
    binding: Option<keys::Binding>,
    links: HashMap<commands::Opened, Reply<()>>,
}

struct App {
    handle: AppHandle,
    poster: Poster,
    clock: Clock,
    profile: Arc<Profile>,
    build: Build,
    account_generation: Id,
    serial: Id,
    host_session: Session,

    account: crate::account::Account,
    session: crate::session::Session,
    chat: crate::chat::Chat,
    settings: Store,
    lifecycle: Lifecycle,
    window: Window,
    bridge: crate::bridge::Bridge,
    shortcuts: shortcuts::Manager,

    stream: Stream,
    link: relay::Link,
    surface: Surface,
    /// Held while a renewed token is written.
    credential_save: Arc<Mutex<()>>,
    /// None once the shutdown restores it.
    desktop: Option<Desktop>,
    presentation: surface::Presentation,
    integration: integration::Integration,
    shortcut_adapter: Option<Adapter>,
    shortcut_scope: Scope,
    /// The bindings that the shortcut manager knows.
    shared_shortcuts: Shortcuts,
    /// Taken keys that the player already knows about.
    reported_keys: HashSet<String>,
    taken_keys: Vec<String>,
    sign_in: account::SignIn,
    chat_settings: chat::Applied,
    bridge_shared: bridge::Shared,
    /// The status in the log and whether the world ID is known.
    bridge_logged: Option<(BridgeStatus, bool)>,
    game: GameSample,
    samplers: samplers::Samplers,
    waiting: Waiting,
    timer: watch::Sender<Option<Duration>>,
    closing: Option<Closing>,
}

impl App {
    fn now(&self) -> Now {
        self.clock.now()
    }

    fn next_id(&mut self) -> Id {
        self.serial.0 += 1;
        self.serial
    }

    fn apply(&mut self, input: Input) {
        match input {
            Input::Request(generation, request) => self.request(generation, request),
            Input::Event(event) => self.event(event),
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Started => self.start(),
            Event::Resumed => {
                self.chat(crate::chat::Event::Resumed);
                self.event(Event::Account(crate::account::Event::Resumed));
                self.bridge(crate::bridge::Event::Resumed);
                self.session(crate::session::Event::Resumed);
            }
            Event::Tick => self.tick(),
            Event::Lifecycle(event) => self.lifecycle(event),
            Event::Window(event) => self.window(event),
            Event::Surface(event) => self.surface(event),
            Event::Account(event) => {
                self.presentation.credentials_read |=
                    matches!(event, crate::account::Event::Read { .. });
                self.account(event);
                self.start_presentation();
                self.leave_setup();
            }
            Event::Settings(event) => {
                if let Err(fault) = self.settings(event) {
                    log::warn!(error:? = fault.code; "settings change refused");
                }
            }
            Event::Bridge(event) => self.bridge(event),
            Event::BridgeMode(request, result) => self.bridge_mode_done(request, result),
            Event::Chat(event) => self.chat(event),
            Event::Shortcuts(event) => self.shortcuts(event),
            Event::Tray(action) => self.tray(action),
            Event::Socket(output, handled) => self.socket(output, handled),
            Event::Game(sample) => self.sample_game(sample),
            Event::Foreground(sample) => self.sample_foreground(sample),
            Event::LinkOpened(id, result) => self.link_opened(id, result),
            Event::LoginApplied(result) => self.login_applied(result),
            #[cfg(target_os = "linux")]
            Event::CursorInspected { missing } => self.cursor_inspected(missing),
            #[cfg(target_os = "linux")]
            Event::CursorRepaired(outcome) => self.cursor_repaired(outcome),
            Event::Update(version) => self.build.update = Some(version),
            Event::DesktopRestored => self.desktop_restored(),
            Event::Exiting => self.save_at_exit(),
        }
    }

    /// The bridge comes before chat, so that the relay knows the server before a message to it.
    fn tick(&mut self) {
        use crate::{account, bridge, chat, lifecycle, session, settings, window};
        let now = self.now().mono;
        let due = |deadline: Option<Duration>| deadline.is_some_and(|at| at <= now);
        if due(self.lifecycle.next_deadline()) {
            self.lifecycle(lifecycle::Event::Deadline);
        }
        if due(self.presentation.deadline()) {
            self.poll_presentation();
        }
        if due(self.window.next_deadline()) {
            self.window(window::Event::Deadline);
        }
        if due(self.account.next_deadline()) {
            self.account(account::Event::Tick);
        }
        if due(self.session.next_deadline()) {
            let random = rand::random();
            self.session(session::Event::Tick { random });
        }
        if due(self.bridge.deadline()) {
            self.bridge(bridge::Event::Tick);
        }
        if due(self.chat.next_deadline()) {
            self.chat(chat::Event::Tick);
        }
        if due(self.settings.deadline()) {
            self.event(Event::Settings(settings::Event::Tick));
        }
    }

    fn settle(&mut self) {
        self.update_residency();
        if self.stream.is_open() {
            let state = self.state();
            self.stream.publish(state);
        }
        self.refresh_tray();
        self.update_desktop();
        self.finish_closing();
        let next = [
            self.lifecycle.next_deadline(),
            self.presentation.deadline(),
            self.window.next_deadline(),
            self.account.next_deadline(),
            self.session.next_deadline(),
            self.bridge.deadline(),
            self.chat.next_deadline(),
            self.settings.deadline(),
            self.closing.as_ref().and_then(Closing::deadline),
        ];
        let next = next.into_iter().flatten().min();
        self.timer
            .send_if_modified(|current| std::mem::replace(current, next) != next);
    }

    fn state(&self) -> State {
        State {
            build: self.build.clone(),
            account: self
                .account
                .projection(self.settings.settings().setup.onboarded),
            session: self.session.projection(),
            window: self
                .window
                .projection(self.integration.has_tray(), self.integration.login()),
            preferences: self.settings.projection(self.shortcuts.keys()),
            chat: self.chat.section(),
            bridge: self.bridge.projection(self.now()),
        }
    }

    fn snapshot(&mut self) {
        let state = self.state();
        self.stream.snapshot(
            self.account_generation,
            state,
            self.chat.rows(),
            self.chat.drafts(),
        );
    }

    /// The page needs the current state before it acts on `value`.
    fn act(&mut self, value: UiAction) {
        self.send(UpdateBody::Action { value });
    }

    fn send(&mut self, body: UpdateBody) {
        if self.stream.is_open() {
            let state = self.state();
            self.stream.publish(state);
            self.stream.send(body);
        }
    }

    fn notice(&mut self, code: Code) {
        self.act(UiAction::Notice { code, verb: None });
    }
}

/// Ticks when the earliest deadline passes.
async fn run_timer(clock: Clock, mut deadline: watch::Receiver<Option<Duration>>, poster: Poster) {
    loop {
        let next = *deadline.borrow_and_update();
        let wait = async {
            match next {
                Some(at) => tokio::time::sleep_until((clock.0 + at).into()).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            changed = deadline.changed() => if changed.is_err() { return },
            () = wait => if !poster.deliver(Event::Tick).await { return },
        }
    }
}
