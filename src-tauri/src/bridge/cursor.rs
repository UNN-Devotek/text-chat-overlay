use super::{
    Snapshot,
    export::{Export, State},
};
use std::{collections::BTreeSet, time::Duration};

const LEASE: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub(super) struct Live {
    pub snapshot: Snapshot,
    pub session: String,
    pub sequence: u64,
    pub observation: u64,
    pub evidence: Duration,
    pub until: Duration,
}

impl Live {
    pub fn age(&self, now: Duration) -> u64 {
        (now + LEASE)
            .saturating_sub(self.evidence)
            .as_millis()
            .min(60_000) as u64
    }
}

#[derive(Default)]
pub(super) struct Cursor {
    last: Option<Export>,
    retired: BTreeSet<(String, Option<String>)>,
    baseline: bool,
    evidence: Duration,
    live: Option<Live>,
}

impl Cursor {
    pub fn current(&self, now: Duration) -> Option<&Live> {
        self.live.as_ref().filter(|s| now < s.until)
    }

    /// Whether the document is newer than an earlier one of the same file.
    pub fn accept(&mut self, doc: Export, start: Duration, now: Duration) -> bool {
        let previous = self.last.as_ref();
        let session_changed = previous.is_none_or(|old| old.session_id != doc.session_id);
        let world_changed =
            previous.is_some_and(|old| old.world_generation != doc.world_generation);
        let same_observation = !session_changed
            && previous.is_some_and(|old| old.observation_sequence == doc.observation_sequence);
        let retired = self.retired.len() >= 512
            || self.retired.contains(&(doc.session_id.clone(), None))
            || self
                .retired
                .contains(&(doc.session_id.clone(), Some(doc.world_generation.clone())));
        if retired
            || previous.is_some_and(|old| {
                !session_changed
                    && (doc.sequence < old.sequence
                        || doc.observation_sequence < old.observation_sequence
                        || (doc.sequence == old.sequence && doc != *old)
                        || (same_observation
                            && doc.state != State::Inactive
                            && !doc.same_content(old)))
            })
        {
            self.live = None;
            self.baseline = false;
            return false;
        }
        if previous == Some(&doc) {
            return false;
        }
        if let Some(old) = previous
            && (session_changed || world_changed)
        {
            self.retired.insert((
                old.session_id.clone(),
                (!session_changed).then(|| old.world_generation.clone()),
            ));
        }
        let deadline =
            (start + LEASE).saturating_sub(Duration::from_secs_f64(doc.observation_age_ms / 1000.));
        self.evidence = if same_observation {
            deadline.min(self.evidence)
        } else {
            deadline
        };
        let was_live = self.current(now).is_some() && !self.baseline;
        self.live = if session_changed {
            if was_live && doc.state == State::Active {
                self.live.take().map(|mut live| {
                    live.until = live.until.min(start + Duration::from_secs(5));
                    live
                })
            } else {
                None
            }
        } else if match doc.state {
            State::Inactive => false,
            State::Holding => same_observation && was_live,
            State::Active => !same_observation || was_live || self.baseline,
        } {
            doc.snapshot(self.evidence.saturating_sub(LEASE))
                .map(|snapshot| Live {
                    snapshot,
                    session: doc.session_id.clone(),
                    sequence: doc.sequence,
                    observation: doc.observation_sequence,
                    evidence: self.evidence,
                    until: self.evidence.min(start + LEASE),
                })
        } else {
            None
        };
        self.baseline = session_changed;
        self.last.replace(doc).is_some()
    }
}
