use serde_json::Value;

use super::{
    stream::Sink,
    types::{
        AccountOp, BindingOp, BridgeMode, BridgeModeOp, Code, Draft, DraftEdit, Fault, Gesture,
        GestureMode, LinkOp, Measurement, Navigation, PanelOp, PreferenceOp, Submission, Submit,
        SurfaceOp,
    },
};
use crate::{ids::Id, settings::model::Bounds};

pub type Outcome<T> = Result<T, Fault>;

/// Answers a command once. A dropped reply answers with `closing`, so no promise stays open.
pub struct Reply<T>(Option<Box<dyn FnOnce(Outcome<T>)>>);

impl<T> Reply<T> {
    pub fn new(answer: impl FnOnce(Outcome<T>) + 'static) -> Self {
        Self(Some(Box::new(answer)))
    }

    pub fn send(mut self, outcome: Outcome<T>) {
        self.answer(outcome);
    }

    fn answer(&mut self, outcome: Outcome<T>) {
        if let Some(answer) = self.0.take() {
            answer(outcome);
        }
    }
}

impl<T> Drop for Reply<T> {
    fn drop(&mut self) {
        self.answer(Err(Code::Closing.into()));
    }
}

pub enum Request {
    Subscribe(Sink, Reply<()>),
    Account(AccountOp, Reply<()>),
    BridgeMode(BridgeModeOp, Reply<BridgeMode>),
    Panel(PanelOp, Reply<()>),
    Preferences(PreferenceOp, Reply<()>),
    Binding(BindingOp, Reply<()>),
    Navigate(Navigation, Reply<()>),
    Draft(DraftEdit, Reply<Draft>),
    Submit(Submit, Reply<Submission>),
    Surface(SurfaceOp, Reply<Option<Bounds>>),
    Layout(Measurement, Reply<()>),
    Gesture(Gesture, Reply<Option<GestureMode>>),
    OpenLink(LinkOp, Reply<()>),
}

/// The parser message can quote the submitted value and is dropped.
pub fn argument<T: serde::de::DeserializeOwned>(payload: &Value, name: &str) -> Result<T, Code> {
    let value = payload.get(name).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value).map_err(|_| Code::Invalid)
}

/// The account generation that a command must match, for commands that name one.
pub fn generation(command: &str, payload: &Value) -> Result<Option<Id>, Code> {
    match command {
        "preferences" | "navigate" | "draft" | "submit" => {
            argument(payload, "accountGeneration").map(Some)
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use serde_json::json;

    use super::*;

    #[test]
    fn a_reply_answers_exactly_once() {
        let answers = Rc::new(RefCell::new(Vec::new()));
        let reply = || {
            let answers = answers.clone();
            Reply::new(move |outcome: Outcome<u8>| answers.borrow_mut().push(outcome))
        };
        reply().send(Ok(1));
        drop(reply());
        assert_eq!(*answers.borrow(), [Ok(1), Err(Code::Closing.into())]);
    }

    #[test]
    fn account_commands_require_a_generation() {
        assert_eq!(generation("submit", &json!({})), Err(Code::Invalid));
        assert_eq!(
            generation("submit", &json!({"accountGeneration": "3"})),
            Ok(Some(Id(3)))
        );
        assert_eq!(generation("layout", &json!({})), Ok(None));
    }
}
