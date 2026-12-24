use super::{whispers::same_name, *};

const MAX_AGE: Duration = Duration::from_secs(300);

struct Queued {
    at: Now,
    draft: Draft,
    message: OutgoingMessage,
}
impl Queued {
    fn expiry(&self) -> Duration {
        // A message exactly five minutes old is still eligible.
        self.at.mono + MAX_AGE + Duration::from_nanos(1)
    }
    /// `mono` stops on Linux while the computer sleeps, so the wall clock counts too.
    fn is_expired(&self, now: Now) -> bool {
        now.mono >= self.expiry()
            || now.unix_ms.saturating_sub(self.at.unix_ms) > MAX_AGE.as_millis() as i64
    }
}
struct Pending {
    operation: Id,
    draft: Draft,
    message: Option<OutgoingMessage>,
    submission: Submission,
    queued: bool,
}
struct Echo {
    at: Duration,
    draft: Draft,
    message: OutgoingMessage,
    /// The text of a copy that the relay returns without escaping it.
    decoded: String,
}
impl Echo {
    fn has_text(&self, text: &str) -> bool {
        self.message.message == text || self.decoded == text
    }
}
#[derive(Default)]
pub(super) struct Outbox {
    queue: VecDeque<Queued>,
    pending: Option<Pending>,
    echoes: Vec<Echo>,
    next: Duration,
    stopped: bool,
}
impl Outbox {
    pub(super) fn len(&self) -> u32 {
        self.queue.len() as u32
    }
    pub(super) fn submitting(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| !p.queued)
    }
    fn flushing(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.queued)
    }
    fn draining(&self) -> bool {
        !self.stopped && !self.queue.is_empty()
    }
}

impl Chat {
    pub fn next_deadline(&self) -> Option<Duration> {
        let outbox = &self.outbox;
        let expiry = outbox
            .queue
            .get(usize::from(outbox.flushing()))
            .map(Queued::expiry);
        let flush = (self.socket.is_some()
            && outbox.pending.is_none()
            && !outbox.stopped
            && !outbox.queue.is_empty())
        .then_some(outbox.next);
        expiry.into_iter().chain(flush).min()
    }
    pub(super) fn store(&mut self, view: &View, text: &str) {
        if text.is_empty() {
            self.drafts.remove(view);
        } else {
            // From here on the view belongs to the player.
            self.startup = false;
            self.drafts.insert(view.clone(), text.to_owned());
        }
    }
    fn clear(&mut self, draft: &Draft, effects: &mut Vec<Effect>) {
        if self.drafts.get(&draft.view) == Some(&draft.text) {
            self.drafts.remove(&draft.view);
            effects.push(reroute(self.draft(&draft.view)));
        }
    }
    pub fn game_error(&self, channel: Channel) -> Option<Code> {
        if !channel.needs_game_context() {
            None
        } else if !self.game {
            Some(Code::GameNotRunning)
        } else if !self.bridge {
            Some(Code::NoBridge)
        } else if self.socket.is_none() {
            Some(Code::Offline)
        } else if !self.sendable.contains(&channel) {
            Some(Code::NoGameRoute)
        } else {
            None
        }
    }
    pub(super) fn submit(&mut self, now: Now, input: Submit, effects: &mut Vec<Effect>) {
        if let Err(reason) = self.start(now, input, effects) {
            effects.push(Effect::Submitted(Err(reason)));
        }
    }
    fn start(&mut self, now: Now, input: Submit, effects: &mut Vec<Effect>) -> Result<(), Code> {
        if !self.active {
            return Err(Code::Denied);
        }
        if input.view == View::Inbox {
            return Err(Code::ReadOnly);
        }
        if input.view != self.view || !self.valid(&input.view) {
            return Err(Code::WrongTarget);
        }
        if input.text.trim().is_empty() {
            return Err(Code::Invalid);
        }
        self.store(&input.view, &input.text);
        let (draft, body) = self.resolve(input.view, input.text);
        if draft.route != input.route {
            return Err(Code::WrongTarget);
        }
        if let Route::Unavailable { reason } = draft.route {
            return Err(reason);
        }
        if draft.limit.is_some_and(|limit| draft.used > limit) {
            return Err(Code::TooLong);
        }
        let queueable = !draft.text.trim_start().starts_with('/')
            && matches!(
                draft.route,
                Route::Message {
                    channel: Channel::Global | Channel::Trade | Channel::Event,
                    ..
                }
            );
        let queued = queueable && (self.socket.is_none() || self.outbox.draining());
        if self.outbox.submitting() || (self.outbox.flushing() && !queued) {
            return Err(Code::Busy);
        }
        self.operation += 1;
        let operation = Id(self.operation);
        let mut message = None;
        let submission = match &draft.route {
            Route::Help | Route::Keybinds => {
                self.clear(&draft, effects);
                effects.push(Effect::Submitted(Ok(if draft.route == Route::Help {
                    Submission::Help
                } else {
                    Submission::Keybinds
                })));
                return Ok(());
            }
            Route::Hide => {
                effects.push(Effect::Hide { operation });
                Submission::Hidden
            }
            Route::Lookup { target } => {
                if page(target).is_none() {
                    return Err(Code::Usage);
                }
                effects.push(Effect::Open {
                    operation,
                    target: target.clone(),
                });
                Submission::Opened
            }
            Route::Message { channel, peer } | Route::Command { channel, peer } => {
                if let Some(code) = self.game_error(*channel) {
                    return Err(code);
                }
                let outgoing = OutgoingMessage {
                    channel: *channel,
                    message: body,
                    whisper_target: peer.clone(),
                };
                if queued {
                    if self.outbox.queue.len() >= 50 {
                        let oldest = usize::from(self.outbox.flushing());
                        self.outbox.queue.remove(oldest);
                    }
                    self.clear(&draft, effects);
                    self.outbox.queue.push_back(Queued {
                        at: now,
                        draft,
                        message: outgoing,
                    });
                    effects.push(Effect::Submitted(Ok(Submission::Queued)));
                    effects.push(Effect::ReturnFocus);
                    return Ok(());
                }
                let socket = self.socket.ok_or(Code::NotQueueable)?;
                effects.push(Effect::Write {
                    operation,
                    socket,
                    message: outgoing.clone(),
                });
                message = Some(outgoing);
                Submission::Written
            }
            Route::Unavailable { reason } => return Err(*reason),
        };
        self.outbox.pending = Some(Pending {
            operation,
            draft,
            message,
            submission,
            queued: false,
        });
        Ok(())
    }
    pub(super) fn expire(&mut self, now: Now) {
        self.outbox
            .echoes
            .retain(|e| now.mono.saturating_sub(e.at) < Duration::from_secs(10));
        let mut pending = self.outbox.flushing();
        self.outbox
            .queue
            .retain(|q| std::mem::take(&mut pending) || !q.is_expired(now));
    }
    pub(super) fn flush(&mut self, time: Duration, effects: &mut Vec<Effect>) {
        if self.outbox.pending.is_some() || self.outbox.stopped || time < self.outbox.next {
            return;
        }
        let (Some(socket), Some(front)) = (self.socket, self.outbox.queue.front()) else {
            return;
        };
        self.operation += 1;
        let operation = Id(self.operation);
        effects.push(Effect::Write {
            socket,
            operation,
            message: front.message.clone(),
        });
        self.outbox.pending = Some(Pending {
            operation,
            draft: front.draft.clone(),
            message: Some(front.message.clone()),
            submission: Submission::Written,
            queued: true,
        });
        self.outbox.next = time + Duration::from_secs(1);
    }
    pub(super) fn complete(
        &mut self,
        time: Duration,
        operation: Id,
        result: Result<(), Code>,
        effects: &mut Vec<Effect>,
    ) {
        if self
            .outbox
            .pending
            .as_ref()
            .is_none_or(|p| p.operation != operation)
        {
            return;
        }
        let Some(pending) = self.outbox.pending.take() else {
            return;
        };
        if pending.queued {
            if result == Err(Code::Busy) {
                return;
            }
            self.outbox.stopped = result.is_err();
            if result == Err(Code::Unwritten) {
                return;
            }
            self.outbox.queue.pop_front();
            if let Err(code) = result {
                effects.push(notice(code));
                self.restore(&pending.draft, effects);
                return;
            }
        } else {
            effects.push(Effect::Submitted(result.map(|()| pending.submission)));
            if result.is_err() {
                return;
            }
            self.clear(&pending.draft, effects);
        }
        let Some(message) = pending.message else {
            return;
        };
        if !pending.queued && message.channel != Channel::Dm {
            effects.push(Effect::ReturnFocus);
        }
        if matches!(pending.draft.route, Route::Command { .. }) {
            let verb = message.message.split_whitespace().next().map(str::to_owned);
            effects.push(action(UiAction::Notice {
                code: Code::SentCommand,
                verb,
            }));
        } else {
            self.outbox.echoes.push(Echo {
                at: time,
                draft: pending.draft,
                decoded: format::plain(&format::spans(&message.message)),
                message,
            });
        }
    }
    /// The peer of the oldest whisper with this text that waits for its echo.
    pub(super) fn sent_to(&self, text: &str) -> Option<String> {
        let mut echoes = self.outbox.echoes.iter();
        echoes.find_map(|echo| {
            let peer = echo.message.whisper_target.as_ref()?;
            echo.has_text(text).then(|| peer.clone())
        })
    }
    /// True once for the relay's copy of each sent message.
    pub(super) fn is_echo(&mut self, channel: Channel, text: &str, target: Option<&str>) -> bool {
        let index = self.outbox.echoes.iter().position(|echo| {
            let sent = echo.message.whisper_target.as_deref();
            echo.message.channel == channel
                && echo.has_text(text)
                && sent.is_none_or(|sent| target.is_some_and(|name| same_name(sent, name)))
        });
        index
            .map(|index| self.outbox.echoes.remove(index))
            .is_some()
    }
    pub(super) fn disconnect(&mut self, effects: &mut Vec<Effect>) {
        let queued = self.outbox.flushing();
        if queued {
            self.outbox.queue.pop_front();
        }
        let pending = self.outbox.pending.take_if(|p| p.message.is_some());
        let mut uncertain = None;
        if let Some(pending) = pending {
            if queued {
                uncertain = Some(pending.draft);
            } else {
                effects.push(Effect::Submitted(Err(Code::Uncertain)));
            }
        }
        self.outbox.stopped = false;
        let echoes = std::mem::take(&mut self.outbox.echoes);
        if uncertain.is_some() || !echoes.is_empty() {
            effects.push(notice(Code::DeliveryUnconfirmed));
        }
        let newest_first = echoes.into_iter().rev().map(|echo| echo.draft);
        for draft in uncertain.into_iter().chain(newest_first) {
            self.restore(&draft, effects);
        }
    }
    /// Puts the text back only into an empty composer.
    fn restore(&mut self, draft: &Draft, effects: &mut Vec<Effect>) {
        if !self.drafts.contains_key(&draft.view) {
            self.store(&draft.view, &draft.text);
            effects.push(reroute(self.draft(&draft.view)));
        }
    }
}
