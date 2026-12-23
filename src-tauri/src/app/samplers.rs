use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant, SystemTime},
};

use tauri::async_runtime;

use super::{
    Event, Poster,
    native::{self, FOREGROUND_INTERVAL, Session},
};
use crate::{
    account, lifecycle,
    platform::{ForegroundSampler, GameDetector, WindowError},
};

const PRESENCE_INTERVAL: Duration = Duration::from_millis(2500);
const SLEEP_GAP: Duration = Duration::from_secs(30);

/// Threads that watch the game. Dropping this ends them.
#[derive(Default)]
pub(super) struct Samplers {
    _presence: Option<Sender<()>>,
    foreground: Option<Sender<bool>>,
}

impl Samplers {
    pub(super) fn start(session: Session, poster: &Poster) -> Self {
        let (presence, stop) = mpsc::channel();
        let watcher = poster.clone();
        thread::spawn(move || watch_presence(&stop, &watcher));
        let foreground = native::foreground_sampler(session).map(|sampler| {
            let (sender, running) = mpsc::channel();
            let poster = poster.clone();
            thread::spawn(move || watch_foreground(sampler, &running, &poster));
            sender
        });
        if foreground.is_some() {
            poster.post(Event::Lifecycle(lifecycle::Event::Detection(true)));
        }
        Self {
            _presence: Some(presence),
            foreground,
        }
    }

    /// The foreground matters only while the game runs.
    pub(super) fn set_running(&self, running: bool) {
        if let Some(foreground) = &self.foreground {
            let _ = foreground.send(running);
        }
    }
}

fn watch_presence(stop: &Receiver<()>, poster: &Poster) {
    let mut detector = native::detector();
    let mut seen = SystemTime::now();
    loop {
        let started = Instant::now();
        if seen.elapsed().is_ok_and(|gap| gap > SLEEP_GAP) {
            poster.post(Event::Account(account::Event::Resumed));
        }
        seen = SystemTime::now();
        let sample = detector.sample();
        if !async_runtime::block_on(poster.deliver(Event::Game(sample))) {
            return;
        }
        let rest = PRESENCE_INTERVAL.saturating_sub(started.elapsed());
        if stop.recv_timeout(rest) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

fn watch_foreground(
    mut sampler: impl ForegroundSampler,
    running: &Receiver<bool>,
    poster: &Poster,
) {
    let mut active = false;
    loop {
        let change = match active {
            true => running.recv_timeout(FOREGROUND_INTERVAL),
            false => running.recv().map_err(RecvTimeoutError::from),
        };
        match change {
            Ok(running) => active = running,
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !active {
            continue;
        }
        let sample = sampler.sample();
        if sample == Err(WindowError::Unsupported) {
            poster.post(Event::Lifecycle(lifecycle::Event::Detection(false)));
            return;
        }
        if !async_runtime::block_on(poster.deliver(Event::Foreground(sample))) {
            return;
        }
    }
}
