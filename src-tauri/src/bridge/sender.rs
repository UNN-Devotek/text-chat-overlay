use super::{Channel, Duration, Effect, GameContext, Id, Live};

#[derive(Default)]
pub(super) struct Sender {
    pub socket: Option<Id>,
    pub channels: Vec<Channel>,
    sent: Option<Live>,
    at: Option<Duration>,
    clearing: bool,
}

impl Sender {
    pub fn new(socket: Id, adopted: bool) -> Self {
        Self {
            socket: adopted.then_some(socket),
            ..Self::default()
        }
    }

    pub fn lost(&mut self) {
        self.channels.clear();
        self.clearing = self.sent.is_some();
    }

    pub fn reply(&mut self, socket: Id, world: &str, mut channels: Vec<Channel>) {
        if self.socket == Some(socket)
            && !self.clearing
            && self
                .sent
                .as_ref()
                .is_some_and(|s| s.snapshot.world == world)
            && channels.iter().all(|c| c.needs_game_context())
        {
            channels.sort();
            channels.dedup();
            self.channels = channels;
        }
    }

    pub fn pending_change(&self, live: Option<&Live>) -> Option<Duration> {
        if !self.clearing
            && let (Some(old), Some(new)) = (&self.sent, live)
            && old.snapshot.same_content(&new.snapshot)
        {
            return None;
        }
        self.deadline(live)
    }

    pub fn deadline(&self, live: Option<&Live>) -> Option<Duration> {
        self.socket?;
        let seconds = match (&self.sent, live) {
            _ if self.clearing => 1,
            (None, None) => return None,
            (Some(old), Some(new)) if old.snapshot.same_content(&new.snapshot) => {
                if old.session == new.session && old.observation == new.observation {
                    return None;
                }
                10
            }
            _ => 1,
        };
        Some(
            self.at
                .map_or(Duration::ZERO, |at| at + Duration::from_secs(seconds)),
        )
    }

    pub fn send(&mut self, now: Duration, live: Option<&Live>, effects: &mut Vec<Effect>) {
        let Some(socket) = self.socket else { return };
        if self.deadline(live).is_none_or(|t| now < t) {
            return;
        }
        let live = live.filter(|_| !self.clearing);
        let context = live.map(|s| {
            let data = &s.snapshot;
            GameContext {
                world: data.world.clone(),
                name: data.own_name.clone(),
                server: data.server.clone(),
                party: data.party.clone(),
                nearby: data.nearby.clone(),
                age_ms: s.age(now),
            }
        });
        effects.push(Effect::Context {
            socket,
            context,
            at: now,
        });
        self.sent = live.cloned();
        self.clearing = false;
        self.at = Some(now);
    }
}
