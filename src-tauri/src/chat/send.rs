use super::*;

struct Queued {
    at: Duration,
    draft: Draft,
    message: OutgoingMessage,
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
    channel: Channel,
    text: String,
}
#[derive(Default)]
pub(super) struct Outbox {
    queue: VecDeque<Queued>,
    pending: Option<Pending>,
    echo: Option<Echo>,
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
}

impl Chat {
    pub(super) fn store(&mut self, view: &View, text: &str) {
        if text.is_empty() {
            self.drafts.remove(view);
        } else {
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
        } else if self.own_name.is_none() {
            Some(Code::NoBridge)
        } else if !self.sendable.contains(&channel) {
            Some(Code::NoGameRoute)
        } else {
            None
        }
    }
    pub(super) fn submit(&mut self, time: Duration, input: Submit, effects: &mut Vec<Effect>) {
        if let Err(reason) = self.start(time, input, effects) {
            effects.push(Effect::Submitted(Err(reason)));
        }
    }
    fn start(
        &mut self,
        time: Duration,
        input: Submit,
        effects: &mut Vec<Effect>,
    ) -> Result<(), Code> {
        if !self.active {
            return Err(Code::Denied);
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
        if self.outbox.pending.is_some() {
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
                let Some(socket) = self.socket else {
                    if draft.text.trim_start().starts_with('/')
                        || !matches!(channel, Channel::Global | Channel::Trade | Channel::Event)
                    {
                        return Err(Code::NotQueueable);
                    }
                    if self.outbox.queue.len() >= 50 {
                        self.outbox.queue.pop_front();
                    }
                    self.clear(&draft, effects);
                    self.outbox.queue.push_back(Queued {
                        at: time,
                        draft,
                        message: outgoing,
                    });
                    effects.push(Effect::Submitted(Ok(Submission::Queued)));
                    effects.push(Effect::ReturnFocus);
                    return Ok(());
                };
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
    pub(super) fn expire(&mut self, time: Duration) {
        if self
            .outbox
            .echo
            .as_ref()
            .is_some_and(|e| time.saturating_sub(e.at) >= Duration::from_secs(10))
        {
            self.outbox.echo = None;
        }
        let mut pending = self.outbox.flushing();
        self.outbox.queue.retain(|q| {
            std::mem::take(&mut pending) || time.saturating_sub(q.at) <= Duration::from_secs(300)
        });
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
            if result != Err(Code::Unwritten) {
                self.outbox.queue.pop_front();
            }
            if let Err(code) = result {
                self.outbox.stopped = true;
                effects.push(notice(code));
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
            self.outbox.echo = Some(Echo {
                at: time,
                draft: pending.draft,
                channel: message.channel,
                text: message.message,
            });
        }
    }
    pub(super) fn echo(&mut self, channel: Channel, text: &str) {
        if self
            .outbox
            .echo
            .as_ref()
            .is_some_and(|e| e.channel == channel && e.text == text)
        {
            self.outbox.echo = None;
        }
    }
    pub(super) fn disconnect(&mut self, effects: &mut Vec<Effect>) {
        if self
            .outbox
            .pending
            .as_ref()
            .is_some_and(|p| p.message.is_some())
        {
            if self.outbox.flushing() {
                self.outbox.queue.pop_front();
            } else {
                effects.push(Effect::Submitted(Err(Code::Uncertain)));
            }
            self.outbox.pending = None;
        }
        self.outbox.stopped = false;
        if let Some(echo) = self.outbox.echo.take() {
            effects.push(notice(Code::DeliveryUnconfirmed));
            let view = echo.draft.view;
            if !self.drafts.contains_key(&view) {
                self.store(&view, &echo.draft.text);
                effects.push(reroute(self.draft(&view)));
            }
        }
    }
}
