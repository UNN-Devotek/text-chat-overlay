use super::*;
use crate::{
    config::CHANNEL,
    storage::{files::testing::TestDir, installations::Installation},
};
use serde_json::{Value, json};

fn sample(sequence: u64) -> Value {
    json!({"schemaVersion":2,"environment":CHANNEL,"provider":"xscal","build":"1.0.0","sessionId":"movie-quiet","worldGeneration":"world-quiet","sequence":sequence,"observationSequence":1,"observationAgeMs":100,"state":"active","ownName":"Self","ownId":"42","server":["Peer"],"party":[]})
}
fn doc(v: Value) -> Export {
    parse(v.to_string().as_bytes(), Provider::Xscal).unwrap()
}
fn now(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}

#[test]
fn exact_schema_and_bounded_reader() {
    let dir = TestDir::new();
    let path = dir.write(
        &format!("Data/modsdata/textchatserverbridge-{CHANNEL}.json"),
        &sample(1).to_string(),
    );
    let install = Installation {
        root: dir.0.clone(),
        library: None,
        running: true,
    };
    let paths = discover(&[install], Fallback::Proton { libraries: &[] });
    assert_eq!(paths[0].path, path);
    assert!(read(&paths[0]).is_some());
    std::fs::write(&path, vec![b' '; 8193]).unwrap();
    assert!(read(&paths[0]).is_none());
    for (key, value) in [
        ("extra", json!(1)),
        ("sequence", json!(9007199254740992_u64)),
        ("server", json!(["A", "a"])),
        ("party", json!(["self"])),
        ("nearby", json!(["Z", "A"])),
        ("nearby", json!({})),
        ("environment", json!("other")),
        ("schemaVersion", json!(1)),
        ("ownId", json!("042")),
        ("ownId", json!(42)),
    ] {
        let mut v = sample(1);
        v[key] = value;
        assert!(parse(v.to_string().as_bytes(), Provider::Xscal).is_none());
    }
    let mut v = sample(1);
    v.as_object_mut().unwrap().remove("server");
    assert!(parse(v.to_string().as_bytes(), Provider::Xscal).is_none());
}

#[test]
fn baseline_holding_and_replacement_do_not_extend_evidence() {
    let mut c = Cursor::default();
    let mut accept = |v: Value, ms: u64| {
        let t = now(ms).mono;
        c.accept(doc(v), t, t);
        c.current(t).map(|s| s.until)
    };
    assert_eq!(accept(sample(1), 0), None);
    assert_eq!(accept(sample(1), 500), None);
    assert_eq!(accept(sample(2), 1000), Some(now(29900).mono));
    let mut hold = sample(3);
    hold["state"] = json!("holding");
    assert_eq!(accept(hold, 2000), Some(now(29900).mono));
    let mut replacement = sample(1);
    replacement["sessionId"] = json!("new");
    assert_eq!(accept(replacement.clone(), 3000), Some(now(8000).mono));
    assert_eq!(accept(replacement, 8000), None);
    assert_eq!(accept(sample(4), 9000), None);
}

fn pass(b: &mut Bridge, ms: u64, docs: Vec<Value>) -> Vec<Effect> {
    b.handle(now(ms), Event::Tick);
    let readings = docs
        .into_iter()
        .map(|v| Reading {
            started: now(ms).mono,
            export: Some(doc(v)),
        })
        .collect();
    b.handle(now(ms + 10), Event::Read(b.generation, readings))
}

#[test]
fn discovery_repeats_until_a_mod_answers_and_keeps_known_files() {
    let candidate = |path: &str| Candidate {
        path: path.into(),
        provider: Provider::Xscal,
    };
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    b.handle(
        now(0),
        Event::Discovered(b.generation, vec![candidate("old")]),
    );
    pass(&mut b, 0, vec![sample(1)]);
    assert!(matches!(
        b.handle(now(5000), Event::Tick)[..],
        [Effect::Read(..)]
    ));
    b.handle(now(5000), Event::Read(b.generation, vec![]));
    assert!(matches!(
        b.handle(now(10_000), Event::Tick)[..],
        [Effect::Discover(_)]
    ));
    let found = vec![candidate("new"), candidate("old")];
    let effects = b.handle(now(10_000), Event::Discovered(b.generation, found));
    assert!(matches!(&effects[..], [Effect::Read(_, paths)] if paths.len() == 2));
    let none = Reading {
        started: now(10_000).mono,
        export: None,
    };
    let answer = Reading {
        started: now(10_000).mono,
        export: Some(doc(sample(2))),
    };
    b.handle(now(10_000), Event::Read(b.generation, vec![none, answer]));
    assert_eq!(b.projection(now(10_000)).status, BridgeStatus::Live);
    assert!(matches!(
        b.handle(now(21_000), Event::Tick)[..],
        [Effect::Read(..)]
    ));
}

#[test]
fn a_mod_that_writes_outside_a_world_counts_as_installed() {
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    let path = Candidate {
        path: "menu".into(),
        provider: Provider::Xscal,
    };
    b.handle(now(0), Event::Discovered(Id(1), vec![path]));
    let menu = |sequence| {
        let mut v = sample(sequence);
        v["state"] = json!("inactive");
        v
    };
    for (ms, sequence, status) in [
        (0, 1, BridgeStatus::Waiting),
        (1100, 1, BridgeStatus::Waiting),
        (5000, 2, BridgeStatus::Expired),
    ] {
        pass(&mut b, ms, vec![menu(sequence)]);
        assert_eq!(b.projection(now(ms)).status, status);
    }
}

#[test]
fn context_enables_listed_channels_and_expires_on_use() {
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    let path = Candidate {
        path: "sample".into(),
        provider: Provider::Xscal,
    };
    b.handle(
        now(0),
        Event::Discovered(b.generation, vec![path.clone(), path]),
    );
    b.handle(
        now(0),
        Event::Connected {
            socket: Id(5),
            adopted: true,
        },
    );
    pass(&mut b, 0, vec![sample(1), sample(1)]);
    let effects = pass(&mut b, 1100, vec![sample(2)]);
    assert!(matches!(
        &effects[..],
        [
            Effect::Updated { age_ms: 1210, .. },
            Effect::Context {
                context: Some(GameContext { age_ms: 1210, .. }),
                ..
            }
        ]
    ));
    assert_eq!(b.projection(now(1200)).sendable, [Channel::Server]);
    assert_eq!(b.projection(now(29900)).count, 0);
    let effects = pass(&mut b, 2200, vec![sample(2), sample(2)]);
    assert!(matches!(
        &effects[..],
        [Effect::Cleared, Effect::Context { context: None, .. }]
    ));
    assert_eq!(b.projection(now(2300)).status, BridgeStatus::Conflicting);
}

#[test]
fn disconnect_retains_cursor_and_rate_limited_clear_precedes_replacement() {
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    let path = Candidate {
        path: "sample".into(),
        provider: Provider::Xscal,
    };
    b.handle(now(0), Event::Discovered(b.generation, vec![path]));
    pass(&mut b, 0, vec![sample(1)]);
    pass(&mut b, 1100, vec![sample(2)]);
    for adopted in [false, true] {
        let sent = b.handle(
            now(1200),
            Event::Connected {
                socket: Id(1),
                adopted,
            },
        );
        assert_eq!(sent.len(), usize::from(adopted));
    }
    b.handle(now(1300), Event::Disconnected(Id(1)));
    assert_eq!(b.projection(now(1300)).count, 2);
    b.handle(
        now(2000),
        Event::Connected {
            socket: Id(2),
            adopted: true,
        },
    );
    let mut inactive = sample(3);
    inactive["state"] = json!("inactive");
    pass(&mut b, 2200, vec![inactive]);
    assert_eq!(b.before_chat(), Some(now(3000).mono));
    let mut next = sample(4);
    next["observationSequence"] = json!(2);
    assert!(matches!(
        b.handle(now(3000), Event::Tick).as_slice(),
        [Effect::Context { context: None, .. }]
    ));
    pass(&mut b, 3300, vec![next.clone()]);
    assert_eq!(b.before_chat(), Some(now(4000).mono));
    assert!(matches!(
        b.handle(now(4000), Event::Tick).as_slice(),
        [Effect::Context {
            context: Some(_),
            ..
        }]
    ));
    next["sequence"] = json!(5);
    next["observationSequence"] = json!(3);
    pass(&mut b, 4500, vec![next]);
    assert_eq!(b.before_chat(), None);
    assert!(
        b.handle(now(13999), Event::Tick)
            .iter()
            .all(|e| !matches!(e, Effect::Context { .. }))
    );
    assert!(matches!(
        b.handle(now(14000), Event::Tick).as_slice(),
        [Effect::Context {
            context: Some(_),
            ..
        }]
    ));
}

#[test]
fn discovery_deduplicates_aliases_before_the_first_export() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.0.join("Data/modsdata")).unwrap();
    std::fs::create_dir_all(dir.0.join("Data/ZFE")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.0.join("Data"), dir.0.join("data")).unwrap();
    let install = Installation {
        root: dir.0.clone(),
        library: None,
        running: true,
    };
    let paths = discover(
        &[install],
        Fallback::Windows {
            documents: None,
            local: Some(&dir.0.join("data")),
        },
    );
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|c| !c.path.exists()));
}
