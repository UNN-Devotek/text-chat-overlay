use crate::ids::Id;

use super::types::{Draft, Row, Section, State, Update, UpdateBody};

pub type Sink = Box<dyn Fn(Update)>;

/// Sends the projection to the page. Only changed sections travel after a snapshot.
#[derive(Default)]
pub struct Stream {
    sink: Option<Sink>,
    sent: Option<State>,
    generation: Id,
}

impl Stream {
    /// Replaces the previous subscriber. The caller sends a snapshot next.
    pub fn attach(&mut self, sink: Sink) {
        self.sink = Some(sink);
        self.sent = None;
    }

    /// The page is gone. Nothing is sent until the next one subscribes.
    pub fn detach(&mut self) {
        self.sink = None;
        self.sent = None;
    }

    /// The page received its snapshot.
    pub fn is_open(&self) -> bool {
        self.sent.is_some()
    }

    pub fn snapshot(&mut self, generation: Id, state: State, rows: Vec<Row>, drafts: Vec<Draft>) {
        if self.sink.is_none() {
            return;
        }
        self.generation = generation;
        self.sent = Some(state.clone());
        self.send(UpdateBody::Snapshot {
            state: Box::new(state),
            rows,
            drafts,
        });
    }

    pub fn publish(&mut self, state: State) {
        let Some(sent) = &mut self.sent else {
            return;
        };
        let before = std::mem::replace(sent, state.clone());
        for change in changes(&before, state) {
            self.send(UpdateBody::State { change });
        }
    }

    pub fn send(&self, body: UpdateBody) {
        if let (Some(sink), Some(_)) = (&self.sink, &self.sent) {
            sink(Update {
                account_generation: self.generation,
                body,
            });
        }
    }
}

fn changes(before: &State, after: State) -> Vec<Section> {
    let mut changes = Vec::new();
    macro_rules! compare {
        ($($field:ident => $section:ident),+) => {$(
            if before.$field != after.$field {
                changes.push(Section::$section(after.$field));
            }
        )+};
    }
    compare!(
        build => Build,
        account => Account,
        session => Session,
        window => Window,
        preferences => Preferences,
        chat => Chat,
        bridge => Bridge
    );
    changes
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use super::*;
    use crate::ipc::types::Phase;

    fn state() -> State {
        let fixtures: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/ipc.json")).unwrap();
        fixtures["updates"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|update| {
                match serde_json::from_value::<Update>(update.clone())
                    .unwrap()
                    .body
                {
                    UpdateBody::Snapshot { state, .. } => Some(*state),
                    _ => None,
                }
            })
            .unwrap()
    }

    #[test]
    fn only_changed_sections_follow_a_snapshot() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut stream = Stream::default();
        let sink = log.clone();
        stream.attach(Box::new(move |update| sink.borrow_mut().push(update)));

        let mut state = state();
        stream.publish(state.clone());
        assert!(log.borrow().is_empty(), "nothing may precede the snapshot");

        stream.snapshot(Id(4), state.clone(), Vec::new(), Vec::new());
        state.session.phase = Phase::Backoff;
        stream.publish(state.clone());
        stream.publish(state.clone());

        stream.detach();
        stream.publish(state.clone());
        stream.snapshot(Id(5), state.clone(), Vec::new(), Vec::new());
        assert!(!stream.is_open());

        let log = log.borrow();
        assert_eq!(log.len(), 2);
        assert_eq!(log[1].account_generation, Id(4));
        assert_eq!(
            log[1].body,
            UpdateBody::State {
                change: Section::Session(state.session)
            }
        );
    }
}
