use super::*;
use crate::{
    config::CHANNEL,
    storage::{files::testing::TestDir, installations::Installation},
};
use serde_json::{Value, json};

fn sample(sequence: u64) -> Value {
    json!({"schemaVersion":2,"environment":CHANNEL,"provider":"xscal","build":"1.0.0","sessionId":"movie-quiet","worldGeneration":"world-quiet","worldId":"","wanted":false,"sequence":sequence,"observationSequence":1,"observationAgeMs":100,"state":"active","ownName":"Self","ownId":"42","server":["Peer"],"party":[]})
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
        ("worldId", json!("AB54A98CEB1F0A")),
        ("worldId", json!("+0AB54A98CEB1F0A")),
        ("worldId", json!(42)),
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
fn world_id_is_decoded_from_hexadecimal() {
    for (text, id) in [
        ("FFFFFFFFFFFFFFFF", Some(u64::MAX)),
        ("00AB54A98CEB1F0A", Some(48225308207947530)),
        ("0000000000000000", None),
        ("", None),
    ] {
        let mut v = sample(1);
        v["worldId"] = json!(text);
        assert_eq!(doc(v).snapshot(Duration::ZERO).unwrap().world_id, id);
    }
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

fn connected(files: usize) -> Bridge {
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    let path = Candidate {
        path: "sample".into(),
        provider: Provider::Xscal,
    };
    b.handle(now(0), Event::Discovered(b.generation, vec![path; files]));
    let connected = Event::Connected {
        socket: Id(5),
        random: 0,
    };
    b.handle(now(0), connected);
    b
}

fn sent(effects: Vec<Effect>) -> Vec<ClientFrame> {
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Send(_, frame) => Some(frame),
            _ => None,
        })
        .collect()
}

/// A new observation on the server with this ID.
fn on(world_id: &str, sequence: u64) -> Value {
    let mut v = sample(sequence);
    v["observationSequence"] = json!(sequence);
    v["worldId"] = json!(world_id);
    v["worldGeneration"] = json!(format!("world-{}", world_id.to_lowercase()));
    v
}

const FIRST: &str = "00000000000000A1";
const SECOND: &str = "00000000000000B2";

#[test]
fn a_game_channel_needs_players_and_live_evidence() {
    let mut b = connected(2);
    pass(&mut b, 0, vec![sample(1), sample(1)]);
    let mut own = sample(2);
    pass(&mut b, 1100, vec![own.clone()]);
    assert_eq!(b.projection(now(1200)).sendable, [Channel::Server]);
    assert_eq!(b.players(now(1200), Channel::Server), Some(vec![]));
    assert_eq!(b.players(now(1200), Channel::Party), None);
    assert_eq!(b.players(now(1200), Channel::Local), None);

    own["sequence"] = json!(3);
    own["observationSequence"] = json!(2);
    own["party"] = json!(["Mate"]);
    own["nearby"] = json!(["Peer"]);
    pass(&mut b, 2200, vec![own.clone()]);
    assert_eq!(
        b.players(now(2300), Channel::Party),
        Some(vec!["Mate".into(), "Self".into()])
    );
    assert_eq!(
        b.players(now(2300), Channel::Local),
        Some(vec!["Peer".into()])
    );
    assert_eq!(b.players(now(2300), Channel::Global), None);
    assert_eq!(b.players(now(40_000), Channel::Party), None);
    assert_eq!(b.projection(now(40_000)).count, 0);

    let effects = pass(&mut b, 3300, vec![own.clone(), sample(2)]);
    assert!(matches!(&effects[..], [Effect::Cleared]));
    assert_eq!(b.projection(now(3400)).status, BridgeStatus::Conflicting);
}

#[test]
fn the_server_list_includes_the_team_and_nearby_players() {
    let mut v = sample(1);
    v["party"] = json!(["Mate", "Near"]);
    v["nearby"] = json!(["Near", "peer"]);
    let snapshot = doc(v).snapshot(Duration::ZERO).unwrap();
    assert_eq!(snapshot.server, ["Peer", "Mate", "Near"]);
}

#[test]
fn a_server_is_joined_once_per_connection() {
    let mut b = connected(1);
    assert!(sent(pass(&mut b, 0, vec![on(FIRST, 1)])).is_empty());
    assert!(matches!(
        &sent(pass(&mut b, 1100, vec![on(FIRST, 2)]))[..],
        [
            ClientFrame::JoinServer { server_id: 0xA1 },
            ClientFrame::ServerList { wanted: false, players }
        ] if players == &["Peer"]
    ));
    assert!(sent(pass(&mut b, 2200, vec![on(FIRST, 3)])).is_empty());

    let mut menu = on(FIRST, 4);
    menu["state"] = json!("inactive");
    assert!(sent(pass(&mut b, 3300, vec![menu])).is_empty());
    assert!(matches!(
        sent(pass(&mut b, 4400, vec![on(SECOND, 5)]))[..],
        [
            ClientFrame::JoinServer { server_id: 0xB2 },
            ClientFrame::ServerList { .. }
        ]
    ));

    b.handle(now(5000), Event::Disconnected(Id(5)));
    assert_eq!(b.projection(now(5000)).count, 2);
    assert!(b.projection(now(5000)).sendable.is_empty());
    let again = Event::Connected {
        socket: Id(6),
        random: 0,
    };
    assert!(matches!(
        b.handle(now(6000), again)[..],
        [
            Effect::Send(Id(6), ClientFrame::JoinServer { server_id: 0xB2 }),
            Effect::Send(Id(6), ClientFrame::ServerList { .. }),
            ..
        ]
    ));
}

#[test]
fn the_player_list_follows_the_schedule() {
    let lists = |schedule: Option<PlayerListSchedule>, random| {
        let mut b = connected(1);
        b.handle(
            now(0),
            Event::Connected {
                socket: Id(5),
                random,
            },
        );
        if let Some(schedule) = schedule {
            b.handle(now(0), Event::Schedule(schedule));
        }
        (0..140)
            .filter(|second| {
                let ms = second * 1100;
                let mut frames = sent(b.handle(now(ms), Event::Tick));
                frames.extend(sent(pass(&mut b, ms, vec![sample_at(second + 1)])));
                assert!(
                    frames
                        .iter()
                        .all(|f| matches!(f, ClientFrame::ServerList { .. }))
                );
                !frames.is_empty()
            })
            .map(|second| second * 1100 / 1000)
            .collect::<Vec<_>>()
    };
    assert_eq!(lists(None, 0), [1, 56, 111]);
    assert_eq!(lists(None, u32::MAX), [1, 67, 133]);
    let faster = PlayerListSchedule {
        period: Some(Duration::from_secs(40)),
        jitter: Some(Duration::ZERO),
    };
    assert_eq!(lists(Some(faster), 7), [1, 41, 82, 123]);
}

/// A new observation without a server ID.
fn sample_at(sequence: u64) -> Value {
    let mut v = sample(sequence);
    v["observationSequence"] = json!(sequence);
    v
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
