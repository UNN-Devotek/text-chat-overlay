use super::{ClientFrame, Duration, Effect, Id, PlayerListSchedule, Snapshot};

const PERIOD: Duration = Duration::from_secs(60);
const JITTER: Duration = Duration::from_secs(5);

/// Tells the relay where the player is. The relay keeps the last server when the player leaves it.
#[derive(Default)]
pub(super) struct Sender {
    pub socket: Option<Id>,
    /// Spreads the lists of all players. One value per connection.
    random: u32,
    schedule: PlayerListSchedule,
    joined: Option<u64>,
    /// The world of the last list. `None` if nothing counted since.
    world: Option<u64>,
    list_due: Duration,
}

impl Sender {
    /// The relay can send its schedule before it accepts the connection.
    pub fn connect(&mut self, socket: Id, random: u32) {
        *self = Self {
            socket: Some(socket),
            random,
            schedule: self.schedule,
            ..Self::default()
        }
    }

    pub fn schedule(&mut self, schedule: PlayerListSchedule) {
        self.list_due = self.list_due.saturating_sub(self.interval());
        self.schedule = schedule;
        self.list_due += self.interval();
    }

    fn interval(&self) -> Duration {
        let period = self.schedule.period.unwrap_or(PERIOD);
        let jitter = self.schedule.jitter.unwrap_or(JITTER);
        let share = f64::from(self.random) / f64::from(u32::MAX);
        (period.saturating_sub(jitter) + jitter.mul_f64(2. * share))
            .clamp(Duration::from_secs(5), Duration::from_secs(3600))
    }

    pub fn send(&mut self, now: Duration, snapshot: Option<&Snapshot>, effects: &mut Vec<Effect>) {
        let Some(snapshot) = snapshot else {
            self.world = None;
            return;
        };
        let Some(socket) = self.socket else {
            return;
        };
        if let Some(server_id) = snapshot.world_id
            && self.joined != Some(server_id)
        {
            self.joined = Some(server_id);
            self.list_due = now;
            effects.push(Effect::Send(socket, ClientFrame::JoinServer { server_id }));
        }
        if self.world.replace(snapshot.world) != Some(snapshot.world) {
            self.list_due = now;
        }
        if now >= self.list_due {
            self.list_due = now + self.interval();
            let list = ClientFrame::ServerList {
                wanted: snapshot.wanted,
                players: snapshot.server.clone(),
            };
            effects.push(Effect::Send(socket, list));
        }
    }
}
