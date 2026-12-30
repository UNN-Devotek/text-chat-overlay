use super::*;
use crate::{
    relay::wire::WorldDetails,
    storage::{files::testing::TestDir, installations::Installation},
};
use serde_json::{Value, json};

const FIRST: &str = "00000000000000A1";
const SECOND: &str = "00000000000000B2";
const FIRST_WORLD: World = World {
    id: 0xA1,
    details: Some(WorldDetails {
        world_type: 1,
        world_region: 2,
        is_owner: false,
    }),
};

fn sample(time: u64) -> Value {
    json!({"time": time, "name": "Self", "id": "42", "server": ["Peer"], "party": []})
}

/// The sample with other fields. `null` removes one.
fn with(time: u64, fields: Value) -> Value {
    let mut doc = sample(time);
    for (key, value) in fields.as_object().unwrap() {
        match value {
            Value::Null => doc.as_object_mut().unwrap().remove(key),
            value => doc
                .as_object_mut()
                .unwrap()
                .insert(key.clone(), value.clone()),
        };
    }
    doc
}

fn read_back(doc: &Value) -> Option<Export> {
    parse(doc.to_string().as_bytes())
}

fn now(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}

fn started(files: &[&str]) -> Bridge {
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    let paths = files.iter().map(PathBuf::from).collect();
    b.handle(now(0), Event::Discovered(b.generation, paths));
    connect(&mut b, 0, 5);
    b
}

fn connect(b: &mut Bridge, ms: u64, socket: u64) -> Vec<ClientFrame> {
    let connected = Event::Connected {
        socket: Id(socket),
        random: 0,
    };
    sent(b.handle(now(ms), connected))
}

/// One reading of every file at this time.
fn pass_all(b: &mut Bridge, ms: u64, docs: &[Value]) -> Vec<Effect> {
    b.handle(now(ms), Event::Tick);
    let exports = docs.iter().map(read_back).collect();
    b.handle(now(ms), Event::Read(b.generation, exports))
}

fn pass(b: &mut Bridge, ms: u64, doc: Value) -> Vec<ClientFrame> {
    sent(pass_all(b, ms, &[doc]))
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

/// In a world since the first second, with a party and a nearby player.
fn in_world() -> Bridge {
    let mut b = started(&["file"]);
    pass(&mut b, 0, sample(1));
    let doc = json!({
        "worldId": FIRST, "worldType": 1, "worldRegion": 2, "isOwner": false,
        "party": ["Mate"], "nearby": ["Near"]
    });
    pass(&mut b, 1000, with(2, doc));
    b
}

const ALL: [Channel; 3] = [Channel::Local, Channel::Party, Channel::Server];

#[test]
fn a_leftover_file_never_counts() {
    let mut b = started(&["file"]);
    for second in 0..400 {
        assert!(pass(&mut b, second * 1000, sample(1)).is_empty());
        assert_eq!(
            b.projection(now(second * 1000)).status,
            BridgeStatus::Waiting
        );
    }
    pass(&mut b, 400_000, sample(0));
    let projection = b.projection(now(400_000));
    assert_eq!(projection.status, BridgeStatus::Live);
    assert_eq!(projection.names, ["Self", "Peer"]);
}

#[test]
fn values_last_through_a_reload_and_end_after_five_minutes() {
    let mut b = in_world();
    for second in 2..301 {
        pass(
            &mut b,
            second * 1000,
            with(2, json!({"server": [], "party": []})),
        );
        assert_eq!(b.projection(now(second * 1000)).sendable, ALL);
    }
    assert_eq!(b.projection(now(301_000)).status, BridgeStatus::Expired);
    assert!(b.projection(now(301_000)).names.is_empty());
    assert_eq!(b.players(now(301_000), Channel::Party), None);
}

#[test]
fn the_player_left_the_world_thirty_seconds_after_the_last_document() {
    let mut b = started(&["file"]);
    pass(&mut b, 0, sample(1));
    assert!(!b.is_in_world(now(0)));
    pass(
        &mut b,
        1000,
        with(2, json!({"worldId": FIRST, "server": []})),
    );
    assert!(b.is_in_world(now(30_999)));
    assert!(!b.is_in_world(now(31_000)));
    assert_eq!(b.projection(now(31_000)).status, BridgeStatus::Live);
    pass(&mut b, 60_000, sample(3));
    assert!(b.is_in_world(now(60_000)));

    let mut b = started(&["file"]);
    pass(&mut b, 0, sample(1));
    pass(&mut b, 1000, with(2, json!({"server": []})));
    assert!(!b.is_in_world(now(1000)));
}

#[test]
fn a_new_hud_keeps_the_values_that_it_cannot_read_yet() {
    let mut b = in_world();
    let unknown = json!({"server": null, "party": null});
    pass(&mut b, 121_000, with(3, unknown.clone()));
    let snapshot = b.snapshot(now(121_000)).unwrap();
    assert_eq!(snapshot.world, Some(FIRST_WORLD));
    assert_eq!(snapshot.server, ["Peer", "Mate", "Near"]);
    assert_eq!(snapshot.party, ["Mate"]);
    assert_eq!(snapshot.nearby, ["Near"]);

    pass(&mut b, 300_000, with(4, unknown));
    assert_eq!(b.projection(now(300_999)).sendable, ALL);
    let snapshot = b.snapshot(now(301_000)).unwrap();
    assert_eq!(snapshot.own_name, "Self");
    assert_eq!(snapshot.world, None);
    assert!(snapshot.server.is_empty());
    assert!(b.projection(now(301_000)).sendable.is_empty());
}

#[test]
fn details_last_as_long_as_the_held_world_id() {
    let mut b = in_world();
    let id_only = |time| with(time, json!({"worldId": FIRST}));
    assert!(pass(&mut b, 120_000, id_only(3)).is_empty());
    pass(&mut b, 400_000, sample(4));
    assert_eq!(b.snapshot(now(419_999)).unwrap().world, Some(FIRST_WORLD));
    assert_eq!(b.snapshot(now(420_000)).unwrap().world, None);
    pass(&mut b, 421_000, id_only(5));
    assert_eq!(
        b.snapshot(now(421_000)).unwrap().world,
        Some(World {
            id: 0xA1,
            details: None
        })
    );
}

#[test]
fn an_empty_list_counts_after_fifteen_seconds() {
    let mut b = in_world();
    let empty = |time| with(time, json!({"server": [], "party": [], "nearby": []}));
    let party = |b: &Bridge, ms| b.players(now(ms), Channel::Party).is_some();

    pass(&mut b, 2000, empty(3));
    pass(&mut b, 16_999, empty(4));
    assert!(party(&b, 16_999));
    pass(&mut b, 18_000, empty(5));
    assert_eq!(b.projection(now(18_000)).names, ["Self"]);
    assert_eq!(b.projection(now(18_000)).sendable, [Channel::Server]);

    pass(&mut b, 19_000, with(6, json!({"party": ["Other"]})));
    assert!(party(&b, 19_000));
}

#[test]
fn an_empty_list_starts_again_after_a_name_a_gap_or_a_pause() {
    let empty = |time| with(time, json!({"party": []}));
    let party = |b: &Bridge, ms| b.players(now(ms), Channel::Party).is_some();

    let mut b = in_world();
    for between in [json!(["Mate"]), Value::Null] {
        b = in_world();
        pass(&mut b, 2000, empty(3));
        pass(&mut b, 12_000, with(4, json!({"party": between})));
        pass(&mut b, 22_000, empty(5));
        assert!(party(&b, 22_000));
    }
    // The old HUD ended with an empty list and the new one starts with one.
    pass(&mut b, 100_000, empty(6));
    pass(&mut b, 110_000, empty(7));
    assert!(party(&b, 110_000));
    pass(&mut b, 120_000, empty(8));
    assert!(!party(&b, 120_000));
}

#[test]
fn another_world_id_drops_the_server_and_keeps_the_party() {
    let mut b = in_world();
    let unknown = json!({"worldId": SECOND, "server": null, "party": null, "wanted": true});
    let frames = pass(&mut b, 60_000, with(3, unknown));
    assert!(matches!(
        &frames[..],
        [
            ClientFrame::JoinServer(World { id: 0xB2, details: None }),
            ClientFrame::ServerList { wanted: true, players }
        ] if players == &["Mate"]
    ));
    assert_eq!(
        b.projection(now(60_000)).sendable,
        [Channel::Party, Channel::Server]
    );
}

#[test]
fn without_an_id_a_world_without_a_known_player_is_new() {
    let mut b = in_world();
    let before = b.snapshot(now(1000)).unwrap();
    let unknown = with(3, json!({"server": null}));
    let same = with(4, json!({"server": ["peer", "Mate"], "nearby": ["Near"]}));
    // The party spans worlds.
    let other = with(5, json!({"server": ["Stranger", "Mate"], "party": null}));

    pass(&mut b, 2000, unknown);
    pass(&mut b, 3000, same);
    let snapshot = b.snapshot(now(3000)).unwrap();
    assert_eq!(snapshot.world_number, before.world_number);
    assert_eq!(snapshot.world, Some(FIRST_WORLD));
    assert_eq!(snapshot.nearby, ["Near"]);

    assert!(matches!(
        pass(&mut b, 4000, other)[..],
        [ClientFrame::ServerList { .. }]
    ));
    let snapshot = b.snapshot(now(4000)).unwrap();
    assert_ne!(snapshot.world_number, before.world_number);
    assert_eq!(snapshot.world, None);
    assert_eq!(snapshot.server, ["Stranger", "Mate"]);
    assert!(snapshot.nearby.is_empty());
}

#[test]
fn an_empty_list_does_not_hide_a_new_world() {
    let mut b = in_world();
    for second in 0..=20 {
        pass(
            &mut b,
            60_000 + second * 1000,
            with(3 + second, json!({"server": []})),
        );
    }
    let frames = pass(&mut b, 82_000, with(30, json!({"server": ["Stranger"]})));
    assert!(matches!(
        &frames[..],
        [ClientFrame::ServerList { players, .. }] if players == &["Stranger"]
    ));
    assert_eq!(b.snapshot(now(82_000)).unwrap().world, None);
}

#[test]
fn nearby_players_end_when_the_hud_stops_telling_them() {
    let mut b = in_world();
    let local = |b: &Bridge, ms| b.players(now(ms), Channel::Local).is_some();
    pass(&mut b, 60_000, sample(3));
    pass(&mut b, 70_000, sample(4));
    assert!(local(&b, 70_000));
    pass(&mut b, 80_000, sample(5));
    assert!(!local(&b, 80_000));
}

#[test]
fn a_reconnect_during_a_reload_joins_the_server_again() {
    let mut b = in_world();
    b.handle(now(60_000), Event::Disconnected(Id(5)));
    assert_eq!(b.projection(now(60_000)).count, 4);
    assert!(b.projection(now(60_000)).sendable.is_empty());
    assert!(matches!(
        &connect(&mut b, 61_000, 6)[..],
        [
            ClientFrame::JoinServer(FIRST_WORLD),
            ClientFrame::ServerList { players, .. }
        ] if players == &["Peer", "Mate", "Near"]
    ));
}

#[test]
fn a_server_is_joined_once_per_connection() {
    let mut b = started(&["file"]);
    let on = |id: &str, time| with(time, json!({"worldId": id}));
    assert!(pass(&mut b, 0, on(FIRST, 1)).is_empty());
    assert!(matches!(
        &pass(&mut b, 1000, on(FIRST, 2))[..],
        [
            ClientFrame::JoinServer(World { id: 0xA1, details: None }),
            ClientFrame::ServerList { wanted: false, players }
        ] if players == &["Peer"]
    ));
    assert!(pass(&mut b, 2000, on(FIRST, 3)).is_empty());
    assert!(pass(&mut b, 3000, sample(4)).is_empty());
    assert!(matches!(
        pass(&mut b, 4000, on(SECOND, 5))[..],
        [
            ClientFrame::JoinServer(World {
                id: 0xB2,
                details: None
            }),
            ClientFrame::ServerList { .. }
        ]
    ));
}

#[test]
fn changed_world_details_resend_only_the_join() {
    let mut b = started(&["file"]);
    pass(&mut b, 0, sample(1));
    pass(&mut b, 1000, with(2, json!({"worldId": FIRST})));
    for (time, world_type, world_region, is_owner) in [
        (3, 1, 2, false),
        (4, 1, 2, true),
        (5, 1, 0, true),
        (6, u32::MAX, 0, true),
    ] {
        let doc = with(
            time,
            json!({
                "worldId": FIRST, "worldType": world_type, "worldRegion": world_region, "isOwner": is_owner
            }),
        );
        let frames = pass(&mut b, time * 1000, doc);
        let expected = WorldDetails {
            world_type,
            world_region,
            is_owner,
        };
        assert!(matches!(
            frames[..],
            [ClientFrame::JoinServer(World { id: 0xA1, details: Some(details) })] if details == expected
        ));
    }
    let same = json!({"worldId": FIRST, "worldType": u32::MAX, "worldRegion": 0, "isOwner": true});
    assert!(pass(&mut b, 7000, with(7, same)).is_empty());
    assert!(sent(b.handle(now(55_999), Event::Tick)).is_empty());
    assert!(matches!(
        sent(b.handle(now(56_000), Event::Tick))[..],
        [ClientFrame::ServerList { .. }]
    ));
}

#[test]
fn the_player_list_follows_the_schedule() {
    let lists = |schedule: Option<PlayerListSchedule>, random| {
        let mut b = started(&["file"]);
        let socket = Id(5);
        b.handle(now(0), Event::Connected { socket, random });
        if let Some(schedule) = schedule {
            b.handle(now(0), Event::Schedule(schedule));
        }
        (0..140)
            .map(|second| second * 1100)
            .filter(|ms| {
                let mut frames = sent(b.handle(now(*ms), Event::Tick));
                frames.extend(pass(&mut b, *ms, sample(ms + 1)));
                assert!(
                    frames
                        .iter()
                        .all(|f| matches!(f, ClientFrame::ServerList { .. }))
                );
                !frames.is_empty()
            })
            .map(|ms| ms / 1000)
            .collect::<Vec<_>>()
    };
    assert_eq!(lists(None, 0), [1, 56, 111]);
    assert_eq!(lists(None, u32::MAX), [1, 67, 133]);
    let faster = PlayerListSchedule {
        period: Some(Duration::from_secs(40)),
        jitter: Some(Duration::ZERO),
    };
    assert_eq!(lists(Some(faster), 7), [1, 41, 82, 123]);
    let flood = PlayerListSchedule {
        period: Some(Duration::ZERO),
        jitter: Some(Duration::ZERO),
    };
    assert_eq!(lists(Some(flood), 0)[..3], [1, 6, 12]);
}

#[test]
fn a_game_channel_needs_players() {
    let mut b = started(&["file"]);
    pass(&mut b, 0, sample(1));
    pass(&mut b, 1000, with(2, json!({"server": []})));
    assert_eq!(b.projection(now(1000)).status, BridgeStatus::Live);
    assert!(b.projection(now(1000)).sendable.is_empty());

    pass(&mut b, 2000, with(3, json!({"nearby": ["Near"]})));
    assert_eq!(
        b.projection(now(2000)).sendable,
        [Channel::Local, Channel::Server]
    );
    assert_eq!(
        b.players(now(2000), Channel::Local),
        Some(vec!["Near".into()])
    );
    assert_eq!(b.players(now(2000), Channel::Server), Some(vec![]));
    assert_eq!(b.players(now(2000), Channel::Party), None);
    assert_eq!(b.players(now(2000), Channel::Global), None);

    pass(&mut b, 3000, with(4, json!({"party": ["Mate"]})));
    assert_eq!(
        b.players(now(3000), Channel::Party),
        Some(vec!["Mate".into(), "Self".into()])
    );
}

#[test]
fn the_first_file_that_counts_supplies_the_data() {
    let mut b = started(&["xscal", "zfe"]);
    let named = |time, name| with(time, json!({"name": name}));
    let own_name = |b: &Bridge, ms| b.snapshot(now(ms)).map(|s| s.own_name);

    pass_all(&mut b, 0, &[named(1, "Old"), named(1, "Zfe")]);
    pass_all(&mut b, 1000, &[named(1, "Old"), named(2, "Zfe")]);
    assert_eq!(own_name(&b, 1000).as_deref(), Some("Zfe"));
    pass_all(&mut b, 2000, &[named(2, "Xscal"), named(3, "Zfe")]);
    assert_eq!(own_name(&b, 2000).as_deref(), Some("Xscal"));
    pass_all(&mut b, 200_000, &[named(2, "Xscal"), named(4, "Zfe")]);
    assert_eq!(own_name(&b, 301_999).as_deref(), Some("Xscal"));
    assert_eq!(own_name(&b, 302_000).as_deref(), Some("Zfe"));
}

#[test]
fn a_game_exit_another_account_or_a_sleep_clears_the_data() {
    let mut b = in_world();
    b.handle(now(2000), Event::Stop);
    assert_eq!(b.projection(now(2000)).status, BridgeStatus::Waiting);
    assert_eq!(b.players(now(2000), Channel::Party), None);

    for reset in [Event::AccountChanged, Event::Resumed] {
        let mut b = in_world();
        b.handle(now(2000), Event::Tick);
        let outstanding = b.generation;
        b.handle(now(2000), reset);
        assert!(b.snapshot(now(2000)).is_none());
        connect(&mut b, 2000, 6);
        b.handle(
            now(2000),
            Event::Read(outstanding, vec![read_back(&sample(1))]),
        );
        assert!(pass(&mut b, 3000, with(2, json!({"worldId": FIRST}))).is_empty());
        assert!(b.snapshot(now(3000)).is_none());
        assert_eq!(
            pass(&mut b, 4000, with(3, json!({"worldId": FIRST}))).len(),
            2
        );
    }
}

#[test]
fn the_own_name_is_reported_with_its_account() {
    let mut b = started(&["file"]);
    let names = |effects: Vec<Effect>| {
        effects
            .into_iter()
            .filter_map(|effect| match effect {
                Effect::Named { id, name } => Some((id.to_string(), name)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(names(pass_all(&mut b, 0, &[sample(1)])).is_empty());
    assert_eq!(
        names(pass_all(&mut b, 1000, &[sample(2)])),
        [("42".into(), "Self".into())]
    );
    let nameless = with(3, json!({"id": null}));
    assert!(names(pass_all(&mut b, 2000, &[nameless])).is_empty());
}

#[test]
fn a_document_needs_only_its_time_and_the_own_name() {
    let doc = parse(br#"{"time":1.5,"name":" Self "}"#).unwrap();
    assert_eq!((doc.time, doc.own_name.as_str()), (1.5, "Self"));
    assert!(doc.own_id.is_none() && doc.world.is_none() && !doc.wanted);
    assert!(doc.server.is_none() && doc.party.is_none() && doc.nearby.is_none());

    for broken in [
        with(1, json!({"time": null})),
        with(1, json!({"time": "1"})),
        with(1, json!({"name": null})),
        with(1, json!({"name": " "})),
        with(1, json!({"name": "x".repeat(65)})),
        json!([]),
    ] {
        assert!(read_back(&broken).is_none(), "{broken}");
    }
    assert!(parse(b"{\"time\":1,\"name\":\"Se").is_none());
}

#[test]
fn a_wrong_optional_field_counts_as_missing() {
    let doc = read_back(&json!({
        "time": 1, "name": "Self", "more": {}, "id": 42, "worldId": "+0AB54A98CEB1F0A",
        "worldType": 1, "worldRegion": 2, "isOwner": true,
        "wanted": "yes", "server": {}, "party": "Mate", "nearby": ["Near", 7],
    }))
    .unwrap();
    assert!(doc.own_id.is_none() && doc.world.is_none() && !doc.wanted);
    assert!(doc.server.is_none() && doc.party.is_none() && doc.nearby.is_none());
}

#[test]
fn a_list_keeps_48_clean_names_of_other_players() {
    let longest = "\u{1F600}".repeat(32);
    let names = json!([
        " Peer ",
        "",
        "peer",
        "SELF",
        "a\u{0}b",
        format!("{longest}x"),
        longest
    ]);
    let doc = read_back(&with(1, json!({"server": names}))).unwrap();
    assert_eq!(doc.server.unwrap(), ["Peer".to_owned(), longest]);

    let many: Vec<_> = (0..50).map(|n| format!("Player{n}")).collect();
    let doc = read_back(&with(1, json!({"server": many}))).unwrap();
    assert_eq!(doc.server.unwrap(), many[..48]);
}

#[test]
fn a_world_id_is_decoded_from_hexadecimal() {
    for (text, id) in [
        ("FFFFFFFFFFFFFFFF", Some(u64::MAX)),
        ("00AB54A98CEB1F0A", Some(48225308207947530)),
        ("0000000000000000", None),
        ("AB54A98CEB1F0A", Some(48225308207947530)),
        ("000AB54A98CEB1F0A", None),
        ("", None),
    ] {
        let doc = read_back(&with(1, json!({"worldId": text}))).unwrap();
        assert_eq!(doc.world, id.map(|id| World { id, details: None }));
    }
}

#[test]
fn world_details_are_all_or_none() {
    let mut doc = with(
        1,
        json!({"worldType": 1, "worldRegion": 2, "isOwner": false}),
    );
    assert_eq!(read_back(&doc).unwrap().world, None);
    doc["worldId"] = json!(FIRST);
    assert_eq!(read_back(&doc).unwrap().world, Some(FIRST_WORLD));

    for mut fields in [
        json!({}),
        json!({"worldType": null, "worldRegion": null, "isOwner": null}),
        json!({"worldType": 1, "region": 2, "isOwner": false}),
        json!({"worldType": 1, "worldRegion": 2}),
        json!({"worldType": -1, "worldRegion": 2, "isOwner": true}),
        json!({"worldType": 1, "worldRegion": 1.5, "isOwner": true}),
        json!({"worldType": 1, "worldRegion": 4_294_967_296_u64, "isOwner": true}),
        json!({"worldType": "1", "worldRegion": 2, "isOwner": true}),
        json!({"worldType": 1, "worldRegion": 2, "isOwner": 0}),
    ] {
        fields["time"] = json!(1);
        fields["name"] = json!("Self");
        fields["worldId"] = json!(FIRST);
        assert_eq!(
            read_back(&fields).unwrap().world,
            Some(World {
                id: 0xA1,
                details: None
            }),
            "{fields}"
        );
    }
}

#[test]
fn the_server_list_includes_the_team_and_nearby_players() {
    let mut b = started(&["file"]);
    pass(&mut b, 0, sample(1));
    let team = json!({"party": ["Mate", "Near"], "nearby": ["Near", "peer"]});
    pass(&mut b, 1000, with(2, team));
    let snapshot = b.snapshot(now(1000)).unwrap();
    assert_eq!(snapshot.server, ["Peer", "Mate", "Near"]);
}

#[test]
fn a_file_above_32_kib_is_not_read() {
    let dir = TestDir::new();
    let mut text = sample(1).to_string();
    text.push_str(&" ".repeat(32 * 1024 - text.len()));
    assert!(read(&dir.write("full.json", &text)).is_some());
    text.push(' ');
    assert!(read(&dir.write("above.json", &text)).is_none());
    assert!(read(&dir.0.join("missing.json")).is_none());
}

#[test]
fn an_unreadable_file_changes_nothing() {
    let mut b = in_world();
    b.handle(now(2000), Event::Tick);
    assert!(sent(b.handle(now(2000), Event::Read(b.generation, vec![None]))).is_empty());
    assert_eq!(b.projection(now(2000)).sendable, ALL);
}

#[test]
fn discovery_repeats_until_a_file_counts_and_keeps_known_files() {
    let mut b = Bridge::default();
    b.handle(now(0), Event::Start);
    b.handle(now(0), Event::Discovered(b.generation, vec!["old".into()]));
    pass(&mut b, 0, sample(1));
    assert!(matches!(
        b.handle(now(5000), Event::Tick)[..],
        [Effect::Read(..)]
    ));
    b.handle(now(5000), Event::Read(b.generation, vec![None]));
    assert!(matches!(
        b.handle(now(10_000), Event::Tick)[..],
        [Effect::Discover(_)]
    ));
    let found = vec!["new".into(), "old".into()];
    let effects = b.handle(now(10_000), Event::Discovered(b.generation, found));
    assert!(matches!(&effects[..], [Effect::Read(_, paths)] if paths.len() == 2));
    let exports = vec![None, read_back(&sample(2))];
    b.handle(now(10_000), Event::Read(b.generation, exports));
    assert_eq!(b.projection(now(10_000)).status, BridgeStatus::Live);
    assert!(matches!(
        b.handle(now(21_000), Event::Tick)[..],
        [Effect::Read(..)]
    ));
}

#[test]
fn the_file_of_xscal_comes_before_the_one_of_zfe() {
    let dir = TestDir::new();
    let xscal = dir.write("Data/modsdata/textchatbridge.json", "{}");
    let zfe = dir.write("Data/ZFE/Storage/TextChatServerBridge/state.json", "{}");
    let install = Installation {
        root: dir.0.clone(),
        library: None,
        running: true,
    };
    let paths = discover(&[install], Fallback::Proton { libraries: &[] });
    assert_eq!(paths, [xscal, zfe]);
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
    assert!(paths.iter().all(|path| !path.exists()));
}
