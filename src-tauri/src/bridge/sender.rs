use super::{Channel, Duration, Effect, GameContext, Id, Live};

#[derive(Default)]
pub(super) struct Sender {
    pub socket: Option<Id>,
    pub channels: Vec<Channel>,
    sent: Option<Live>,
    at: Option<Duration>,
}

impl Sender {
    pub fn new(socket: Id, adopted: bool) -> Self {
        Self {
            socket: adopted.then_some(socket),
            ..Self::default()
        }
    }

    pub fn reply(&mut self, socket: Id, world: &str, mut channels: Vec<Channel>) {
        if self.socket == Some(socket)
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

    pub fn send(&mut self, now: Duration, live: Option<&Live>, effects: &mut Vec<Effect>) {
        let Some(socket) = self.socket else { return };
        let elapsed = self.at.map_or(Duration::MAX, |t| now.saturating_sub(t));
        if elapsed < Duration::from_secs(1) {
            return;
        }
        match (&self.sent, live) {
            (None, None) => return,
            (Some(old), Some(new)) => {
                let mut before = old.snapshot.clone();
                before.observed_at = new.snapshot.observed_at;
                if before == new.snapshot
                    && (elapsed < Duration::from_secs(10)
                        || (old.session == new.session && old.observation == new.observation))
                {
                    return;
                }
            }
            _ => {}
        }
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
        self.at = Some(now);
    }
}
