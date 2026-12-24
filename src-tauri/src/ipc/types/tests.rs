use serde::de::DeserializeOwned;
use serde_json::{Value, from_value, json};

use super::*;

fn fixtures() -> Value {
    serde_json::from_str(include_str!("../../../../tests/fixtures/ipc.json")).unwrap()
}

fn round_trip<T: DeserializeOwned + Serialize>(values: &Value) {
    let values = values.as_array().unwrap();
    assert!(!values.is_empty());
    for value in values {
        let typed: T = from_value(value.clone()).unwrap_or_else(|e| panic!("{e}: {value}"));
        // Text keeps the shortest decimal form of f32.
        let text = serde_json::to_string(&typed).unwrap();
        assert_eq!(&serde_json::from_str::<Value>(&text).unwrap(), value);
    }
}

#[test]
fn fixtures_match_every_type() {
    let all = fixtures();
    let inputs = &all["inputs"];
    round_trip::<AccountOp>(&inputs["account"]);
    round_trip::<BridgeModOp>(&inputs["bridge_mod"]);
    round_trip::<PanelOp>(&inputs["panel"]);
    round_trip::<PreferenceOp>(&inputs["preferences"]);
    round_trip::<BindingOp>(&inputs["binding"]);
    round_trip::<Navigation>(&inputs["navigate"]);
    round_trip::<DraftEdit>(&inputs["draft"]);
    round_trip::<Submit>(&inputs["submit"]);
    round_trip::<SurfaceOp>(&inputs["surface"]);
    round_trip::<Measurement>(&inputs["layout"]);
    round_trip::<Gesture>(&inputs["gesture"]);
    round_trip::<LinkOp>(&inputs["open_link"]);
    round_trip::<Probe>(&inputs["probe"]);
    assert_eq!(inputs.as_object().unwrap().len(), 13);

    let results = &all["results"];
    round_trip::<Draft>(&results["draft"]);
    round_trip::<Submission>(&results["submit"]);
    round_trip::<GestureMode>(&results["gesture"]);
    round_trip::<BridgeMod>(&results["bridge_mod"]);
    round_trip::<Fault>(&results["fault"]);
    round_trip::<Update>(&all["updates"]);
}

#[test]
fn inputs_reject_extra_and_missing_keys() {
    let rejected = |valid: Value, change: fn(&mut Value)| {
        assert!(from_value::<Submit>(valid.clone()).is_ok());
        let mut bad = valid;
        change(&mut bad);
        assert!(from_value::<Submit>(bad.clone()).is_err(), "{bad}");
    };
    let submit = json!({"view": {"kind": "whisper", "peer": "A"}, "text": "x",
        "route": {"kind": "message", "channel": 8, "peer": null}});
    rejected(submit.clone(), |v| v["extra"] = json!(1));
    rejected(submit.clone(), |v| v["route"]["extra"] = json!(1));
    rejected(submit.clone(), |v| {
        v["route"].as_object_mut().unwrap().remove("peer");
    });
    rejected(submit, |v| v["view"] = json!({"kind": "channel", "id": 2}));
}

#[test]
fn every_fault_code_has_a_fixture() {
    let all = fixtures();
    let codes: BTreeSet<_> = all["results"]["fault"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fault| fault["code"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(codes.len(), Code::SignInFailed as usize + 1);
}
