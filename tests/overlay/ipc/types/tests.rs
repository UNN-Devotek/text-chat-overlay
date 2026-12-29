use serde::de::DeserializeOwned;
use serde_json::{Value, from_value, json};

use super::*;

fn fixtures() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/ipc.json")).unwrap()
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
    round_trip::<BridgeModeOp>(&inputs["bridge_mode"]);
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
    round_trip::<BridgeMode>(&results["bridge_mode"]);
    round_trip::<Fault>(&results["fault"]);
    round_trip::<Update>(&all["updates"]);
}

fn reject_missing_and_extra<T: DeserializeOwned>(values: &Value) {
    for value in values.as_array().unwrap() {
        let obj = value.as_object().unwrap();
        for key in obj.keys() {
            let mut missing = value.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert!(
                from_value::<T>(missing.clone()).is_err(),
                "missing {key}: {missing}"
            );
        }
        // Internally tagged unit variants (`{"kind": "..."}`) ignore extra keys in serde.
        if !(obj.len() == 1 && obj.contains_key("kind")) {
            let mut extra = value.clone();
            extra["extra"] = json!(1);
            assert!(from_value::<T>(extra.clone()).is_err(), "extra: {extra}");
        }
    }
}

#[test]
fn inputs_reject_extra_and_missing_keys() {
    let inputs = &fixtures()["inputs"];
    reject_missing_and_extra::<AccountOp>(&inputs["account"]);
    reject_missing_and_extra::<BridgeModeOp>(&inputs["bridge_mode"]);
    reject_missing_and_extra::<PanelOp>(&inputs["panel"]);
    reject_missing_and_extra::<PreferenceOp>(&inputs["preferences"]);
    reject_missing_and_extra::<BindingOp>(&inputs["binding"]);
    reject_missing_and_extra::<Navigation>(&inputs["navigate"]);
    reject_missing_and_extra::<DraftEdit>(&inputs["draft"]);
    reject_missing_and_extra::<Submit>(&inputs["submit"]);
    reject_missing_and_extra::<SurfaceOp>(&inputs["surface"]);
    reject_missing_and_extra::<Measurement>(&inputs["layout"]);
    reject_missing_and_extra::<Gesture>(&inputs["gesture"]);
    reject_missing_and_extra::<LinkOp>(&inputs["open_link"]);
    reject_missing_and_extra::<Probe>(&inputs["probe"]);

    let rejected = |valid: Value, change: fn(&mut Value)| {
        assert!(from_value::<Submit>(valid.clone()).is_ok());
        let mut bad = valid;
        change(&mut bad);
        assert!(from_value::<Submit>(bad.clone()).is_err(), "{bad}");
    };
    let submit = json!({"view": {"kind": "whisper", "peer": "A"}, "text": "x",
        "route": {"kind": "message", "channel": 8, "peer": null}});
    rejected(submit.clone(), |v| v["route"]["extra"] = json!(1));
    rejected(submit.clone(), |v| {
        v["route"].as_object_mut().unwrap().remove("peer");
    });
    rejected(submit, |v| v["view"] = json!({"kind": "channel", "id": 2}));

    assert!(
        from_value::<PreferenceOp>(json!({
            "kind": "edit",
            "change": {"kind": "mentionColor"}
        }))
        .is_err()
    );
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
