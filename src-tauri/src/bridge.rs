use std::time::Duration;

/// Live evidence of the bridge mod. Names are other players only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub world: String,
    pub own_name: String,
    pub server: Vec<String>,
    pub party: Option<Vec<String>>,
    pub nearby: Option<Vec<String>>,
    /// Monotonic time of the oldest list.
    pub observed_at: Duration,
}
