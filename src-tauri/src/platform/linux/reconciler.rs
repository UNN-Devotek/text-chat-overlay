use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

pub const RETRY_DELAYS: &[Duration] = &[
    Duration::from_millis(2_500),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

enum Message<T> {
    Target(T),
    Stop,
}

pub enum Step<'a, T> {
    Apply { target: &'a T, last_attempt: bool },
    CleanUp,
}

/// Applies the latest target on its own thread, one step at a time. Dropping it also cleans up.
pub struct Reconciler<T> {
    sender: Sender<Message<T>>,
    finished: Receiver<bool>,
}

impl<T: Send + 'static> Reconciler<T> {
    /// `run` returns whether the step succeeded. A failed target is retried after each delay.
    pub fn spawn(
        delays: &'static [Duration],
        mut run: impl FnMut(Step<T>) -> bool + Send + 'static,
    ) -> Self {
        let (sender, messages) = channel();
        let (finish, finished) = channel();
        thread::spawn(move || {
            apply_targets(&messages, delays, &mut run);
            let _ = finish.send(run(Step::CleanUp));
        });
        Self { sender, finished }
    }

    /// Replaces a target that is waiting or being retried. Send only changes and new game
    /// launches, because each call starts the retries again.
    pub fn set(&self, target: T) {
        let _ = self.sender.send(Message::Target(target));
    }

    /// False if the cleanup fails or exceeds the limit.
    pub fn stop(self, limit: Duration) -> bool {
        let _ = self.sender.send(Message::Stop);
        self.finished.recv_timeout(limit) == Ok(true)
    }
}

fn apply_targets<T>(
    messages: &Receiver<Message<T>>,
    delays: &[Duration],
    run: &mut impl FnMut(Step<T>) -> bool,
) {
    let mut target = None;
    let mut retry = None;
    loop {
        let message = match retry {
            Some(attempt) => messages.recv_timeout(delays[attempt]),
            None => messages.recv().map_err(RecvTimeoutError::from),
        };
        let mut attempt = match message {
            Ok(Message::Target(next)) => {
                target = Some(next);
                0
            }
            Err(RecvTimeoutError::Timeout) => retry.map_or(0, |attempt| attempt + 1),
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Ok(message) = messages.try_recv() {
            let Message::Target(next) = message else {
                return;
            };
            target = Some(next);
            attempt = 0;
        }
        let Some(target) = &target else { continue };
        let last_attempt = attempt == delays.len();
        let applied = run(Step::Apply {
            target,
            last_attempt,
        });
        retry = (!applied && !last_attempt).then_some(attempt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    #[test]
    fn retries_a_failure_then_gives_up_until_the_next_target() {
        const DELAYS: &[Duration] = &[Duration::from_millis(1); 2];
        let (sender, steps) = channel();
        let reconciler = Reconciler::spawn(DELAYS, move |step| {
            let step = match step {
                Step::Apply {
                    target,
                    last_attempt,
                } => Some((*target, last_attempt)),
                Step::CleanUp => None,
            };
            sender.send(step).unwrap();
            step.is_none_or(|(target, _)| target == 2)
        });
        reconciler.set(1);
        for last_attempt in [false, false, true] {
            assert_eq!(steps.recv_timeout(LIMIT), Ok(Some((1, last_attempt))));
        }
        assert!(steps.recv_timeout(Duration::from_millis(50)).is_err());
        reconciler.set(2);
        assert_eq!(steps.recv_timeout(LIMIT), Ok(Some((2, false))));
        assert!(reconciler.stop(LIMIT));
        assert_eq!(steps.recv_timeout(LIMIT), Ok(None));
    }

    #[test]
    fn applies_only_the_latest_waiting_target() {
        let (sender, steps) = channel();
        let (release, gate) = channel::<()>();
        let reconciler = Reconciler::spawn(RETRY_DELAYS, move |step| {
            if let Step::Apply { target, .. } = step {
                sender.send(*target).unwrap();
                gate.recv_timeout(LIMIT).unwrap();
            }
            true
        });
        reconciler.set(1);
        assert_eq!(steps.recv_timeout(LIMIT), Ok(1));
        reconciler.set(2);
        reconciler.set(3);
        release.send(()).unwrap();
        release.send(()).unwrap();
        assert_eq!(steps.recv_timeout(LIMIT), Ok(3));
        assert!(reconciler.stop(LIMIT));
    }

    #[test]
    fn stop_reports_a_failed_cleanup() {
        let reconciler = Reconciler::<bool>::spawn(&[], |step| !matches!(step, Step::CleanUp));
        assert!(!reconciler.stop(LIMIT));
    }
}
