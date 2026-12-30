use super::*;
use crate::{
    ids::{Channel, PlayerId},
    ipc::types::{Change, LayoutEdit},
    storage::files::testing::TestDir,
};
use serde_json::json;
use std::{collections::BTreeMap, fs};

const MAX_ID: PlayerId = PlayerId(42_949_672_954_294_967_295);

fn now(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}
fn edit(change: Change) -> Event {
    Event::Preference(PreferenceOp::Edit { change })
}
fn save(effects: Vec<Effect>) -> (Id, Write) {
    assert_eq!(effects.len(), 1);
    let Effect::Save(id, write) = effects.into_iter().next().unwrap() else {
        panic!()
    };
    (id, write)
}

#[test]
fn migrate_fields_independently_without_restoring_cleared_bindings() {
    let dir = TestDir::new();
    let path=dir.write("settings.json",&json!({
        "setup":{"activeAccount":{"source":"mod","id":"42949672954294967295"},"names":{"42949672954294967295":" PlayerA ","7":"","x":"B"}},
        "appearance":{"fontId":"mono","fontSize":29,"textOpacity":0.315,"showHints":false,"mentionColor":"#4a9fe0","future":17,
            "colors":{"ownName":"#123456","lines":["#112233","#445566"],"tabs":["#112233"],"frame":"red","accent":7,"future":"#123456"}},
        "window":{"bounds":{"x":-45,"height":800}},
        "shortcuts":{"keybinds":{"focus":"","toggle":"Shift+F1"},"presets":[{"bounds":{"x":4,"width":400,"height":500}},{"keybind":""}]},
        "accounts":{"42949672954294967295":{"order":[3,1,3,55,5],"ignoredSenders":[" A ","A","a"],"colors":{"1":"#123456","2":"pink"}},"01":{}}
    }).to_string());
    let mut store = load(&dir.0, 0);
    let s = store.settings();
    let lines = Stops::try_from(vec![Rgb(0x11_22_33), Rgb(0x44_55_66)]).unwrap();
    assert_eq!(store.projection(vec![]).problem, Some(Code::Warning));
    assert_eq!(
        s.appearance,
        Appearance {
            font_id: Font::Mono,
            show_hints: false,
            mention_color: Some(Rgb(0x4A_9F_E0)),
            colors: [
                (ColorPart::OwnName, Paint::Solid(Rgb(0x12_34_56))),
                (ColorPart::Lines, Paint::Gradient(lines)),
            ]
            .into(),
            ..Appearance::default()
        }
    );
    assert_eq!(s.window.bounds.x, Some(-45));
    assert_eq!(s.setup.names, [(MAX_ID, "PlayerA".into())].into());
    assert_eq!(s.accounts.len(), 1);
    let layout = &s.accounts[&MAX_ID];
    assert_eq!(
        layout.order,
        [Channel::Trade, Channel::Global, Channel::Clan]
    );
    assert_eq!(layout.ignored_senders.len(), 2);
    assert_eq!(layout.colors.len(), 1);
    assert!(s.shortcuts.presets[0].bounds.is_none());
    assert!(s.shortcuts.presets[0].keybind.is_empty());
    assert_eq!(s.shortcuts.presets[2].keybind, "Shift+F3");
    let (id, write) = save(store.handle(now(0), Event::Tick));
    write.save(&dir.0).unwrap();
    store.handle(now(1), Event::Written(id, Ok(())));
    assert_eq!(store.projection(vec![]).problem, Some(Code::Warning));
    assert_eq!(store.settled(now(1).mono), Some(Ok(())));
    let root: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(root["schemaVersion"], 1);
    assert_eq!(root["appearance"]["future"], 17);
    assert_eq!(
        root["appearance"]["colors"],
        json!({"ownName":"#123456","lines":["#112233","#445566"]})
    );
    assert_eq!(
        root["setup"]["names"],
        json!({MAX_ID.to_string():"PlayerA"})
    );
    let reloaded = load(&dir.0, 0);
    assert_eq!(reloaded.settings(), store.settings());
    assert!(reloaded.settings().shortcuts.keybinds[&Action::Focus].is_empty());
    assert!(!reloaded.projection(vec![]).dirty);
}

#[test]
fn a_byte_order_mark_is_no_damage() {
    let dir = TestDir::new();
    dir.write(
        "settings.json",
        "\u{feff}{\"appearance\":{\"showHints\":false}}",
    );
    let store = load(&dir.0, 0);
    assert!(!store.settings().appearance.show_hints);
    assert_eq!(store.projection(vec![]).problem, None);
}

#[test]
fn a_change_during_a_write_is_available_before_the_write_ends() {
    let dir = TestDir::new();
    let mut store = load(&dir.0, 0);
    save(store.handle(now(0), edit(Change::ShowHints(false))));
    assert!(
        store
            .handle(now(1), edit(Change::ShowTimestamps(false)))
            .is_empty()
    );
    store.unsaved().unwrap().save(&dir.0).unwrap();
    let reloaded = load(&dir.0, 0);
    assert_eq!(reloaded.settings(), store.settings());
    assert!(reloaded.unsaved().is_none());
}

#[test]
fn quarantine_precedes_replacement_and_newer_schema_blocks_all_saves() {
    let dir = TestDir::new();
    let path = dir.write("settings.json", "{");
    let old = dir.write("settings.corrupt-1.json", "first");
    let mut store = load(&dir.0, 1);
    assert_eq!(store.projection(vec![]).problem, Some(Code::Corrupt));
    let (id, _) = save(store.handle(now(0), Event::Tick));
    store.handle(now(1), Event::Written(id, Err(Code::Storage)));
    assert_eq!(store.projection(vec![]).problem, Some(Code::Storage));
    let (retry, write) = save(store.handle(now(2), Event::Flush));
    write.save(&dir.0).unwrap();
    store.handle(now(3), Event::Written(retry, Ok(())));
    assert_eq!(store.projection(vec![]).problem, Some(Code::Corrupt));
    assert_eq!(store.settled(now(3).mono), Some(Ok(())));
    assert_eq!(fs::read_to_string(old).unwrap(), "first");
    assert_eq!(
        fs::read_to_string(dir.0.join("settings.corrupt-2.json")).unwrap(),
        "{"
    );
    fs::write(&path, r#"{"schemaVersion":2}"#).unwrap();
    let mut store = load(&dir.0, 1);
    assert_eq!(store.projection(vec![]).problem, Some(Code::Incompatible));
    assert_eq!(store.settled(Duration::ZERO), Some(Err(Code::Incompatible)));
    for event in [
        edit(Change::ShowHints(false)),
        Event::Flush,
        Event::Preference(PreferenceOp::RetrySave),
    ] {
        assert!(matches!(
            store.handle(now(0), event).as_slice(),
            [Effect::Rejected(_)]
        ));
    }
    assert!(store.handle(now(1000), Event::Tick).is_empty());
}

#[test]
fn coalesce_latest_edit_serialize_and_retry_only_unsaved_changes() {
    let mut s = Store::default();
    for (ms, size) in [(0, 16), (200, 17)] {
        assert!(s.handle(now(ms), edit(Change::FontSize(size))).is_empty());
    }
    assert!(s.handle(now(599), Event::Tick).is_empty());
    assert_eq!(s.settled(now(599).mono), Some(Ok(())));
    assert_eq!(s.settled(now(600).mono), None);
    let (first, _) = save(s.handle(now(600), Event::Tick));
    assert_eq!(s.settled(now(610).mono), None);
    let desktop = Desktop {
        debug_logging: true,
        ..Desktop::default()
    };
    assert!(s.handle(now(620), Event::Desktop(desktop)).is_empty());
    let (second, write) = save(s.handle(now(630), Event::Written(first, Ok(()))));
    assert_eq!(write.settings.desktop, desktop);
    assert_eq!(write.settings.appearance.font_size, 17);
    s.handle(now(640), Event::Written(first, Ok(())));
    assert!(s.projection(vec![]).dirty);
    s.handle(now(650), Event::Written(second, Err(Code::Storage)));
    assert!(s.projection(vec![]).dirty);
    assert_eq!(s.settled(now(650).mono), Some(Err(Code::Storage)));
    let (retry, _) = save(s.handle(now(660), Event::Preference(PreferenceOp::RetrySave)));
    s.handle(now(670), Event::Written(retry, Ok(())));
    assert!(!s.projection(vec![]).dirty);
    assert_eq!(s.settled(now(670).mono), Some(Ok(())));
    assert!(s.handle(now(680), Event::Flush).is_empty());
}

#[test]
fn a_look_survives_a_restart() {
    let dir = TestDir::new();
    let mut s = load(&dir.0, 0);
    let (first, _) = save(s.handle(now(0), edit(Change::ThemeId(Theme::Chevrons))));
    let look = Event::Preference(PreferenceOp::SaveLook { slot: 2 });
    s.handle(now(0), look);
    let (_, write) = save(s.handle(now(0), Event::Written(first, Ok(()))));
    write.save(&dir.0).unwrap();
    let s = load(&dir.0, 0);
    let look = s.settings().shortcuts.presets[1].look.as_ref();
    assert_eq!(look, Some(&s.settings().appearance));
    assert_eq!(look.unwrap().theme_id, Theme::Chevrons);
}

#[test]
fn a_reset_color_leaves_the_file_and_defaults_clear_the_rest() {
    let dir = TestDir::new();
    dir.write(
        "settings.json",
        r##"{"schemaVersion":1,"appearance":{"colors":{"frame":"#112233","tabs":"#445566"}}}"##,
    );
    let mut s = load(&dir.0, 0);
    let kept: BTreeMap<_, _> = [(ColorPart::Tabs, Paint::Solid(Rgb(0x44_55_66)))].into();
    assert!(
        s.handle(now(0), edit(Change::Colors(kept.clone())))
            .is_empty()
    );
    let (_, write) = save(s.handle(now(400), Event::Tick));
    write.save(&dir.0).unwrap();
    let mut s = load(&dir.0, 0);
    assert_eq!(s.settings().appearance.colors, kept);
    s.handle(now(0), Event::Preference(PreferenceOp::ResetDefaults));
    assert!(s.settings().appearance.colors.is_empty());
}

#[test]
fn the_steps_of_a_channel_color_are_written_once() {
    let mut s = Store::default();
    let account = Setup {
        active_account: Some(AccountRef {
            id: PlayerId(1),
            source: Source::Service,
        }),
        ..Setup::default()
    };
    let (id, _) = save(s.handle(now(0), Event::Setup(account)));
    s.handle(now(0), Event::Written(id, Ok(())));
    for (ms, blue) in [(10, 1), (20, 2)] {
        let layout = LayoutEdit {
            order: vec![],
            hidden: [].into(),
            default_key: None,
            colors: [(Channel::Trade, Rgb(blue))].into(),
        };
        assert!(s.handle(now(ms), edit(Change::Layout(layout))).is_empty());
    }
    assert!(s.handle(now(419), Event::Tick).is_empty());
    let (_, write) = save(s.handle(now(420), Event::Tick));
    assert_eq!(
        write.settings.accounts[&PlayerId(1)].colors[&Channel::Trade],
        Rgb(2)
    );
}

#[test]
fn a_failed_write_keeps_the_deadline_for_a_newer_layout_change() {
    let mut s = Store::default();
    let account = AccountRef {
        id: PlayerId(1),
        source: Source::Service,
    };
    let (first, _) = save(s.handle(
        now(0),
        Event::Setup(Setup {
            active_account: Some(account),
            ..Setup::default()
        }),
    ));
    let layout = LayoutEdit {
        order: vec![],
        hidden: [].into(),
        default_key: None,
        colors: [(Channel::Trade, Rgb(42))].into(),
    };
    assert!(s.handle(now(10), edit(Change::Layout(layout))).is_empty());
    assert!(
        s.handle(now(20), Event::Written(first, Err(Code::Storage)))
            .is_empty()
    );
    assert!(s.handle(now(409), Event::Tick).is_empty());
    let (second, write) = save(s.handle(now(410), Event::Tick));
    assert_eq!(
        write.settings.accounts[&account.id].colors[&Channel::Trade],
        Rgb(42)
    );
    assert!(
        s.handle(now(420), Event::Written(second, Err(Code::Storage)))
            .is_empty()
    );
    assert_eq!(s.deadline(), None);
}

#[test]
fn rejected_setup_is_atomic_and_resets_preserve_account_data() {
    let mut s = Store::default();
    let account = |n| {
        Event::Setup(Setup {
            active_account: Some(AccountRef {
                id: PlayerId(n),
                source: Source::Service,
            }),
            ..Setup::default()
        })
    };
    s.handle(now(0), account(1));
    let binding = |key: &str| Binding {
        action: BindingTarget::Action(Action::Focus),
        keybind: key.into(),
        accepted: false,
    };
    for (key, code) in [
        ("e", Code::Warning),
        ("Shift+F1", Code::Conflict),
        ("Escape", Code::Invalid),
    ] {
        assert!(
            matches!(&s.handle(now(0),Event::Binding(binding(key)))[..],[Effect::Rejected(f)] if f.code==code)
        );
    }
    assert!(!s.settings().setup.onboarded);
    s.handle(
        now(0),
        Event::Ignore {
            sender: " pe\u{202e}er\0 ".into(),
            ignored: true,
        },
    );
    assert!(matches!(
        s.handle(
            now(0),
            Event::Ignore {
                sender: "\u{202e}\0".into(),
                ignored: true,
            },
        )
        .as_slice(),
        [Effect::Rejected(f)] if f.code == Code::Invalid
    ));
    s.handle(now(0), Event::Recent("\u{1f600}".into()));
    s.handle(now(0), Event::Recent("\u{24c2}\u{fe0f}".into()));
    s.handle(now(0), account(2));
    assert_eq!(s.projection(vec![]).layout, Some(Layout::default()));
    s.handle(now(0), account(1));
    s.handle(now(0), Event::Binding(binding("Alt++")));
    s.handle(now(0), Event::Finish);
    let bounds = Bounds {
        x: Some(-10),
        y: Some(0),
        width: 500,
        height: 400,
    };
    s.handle(now(0), Event::ExpandedBounds(bounds));
    s.handle(
        now(0),
        Event::Preference(PreferenceOp::SavePreset { slot: 8 }),
    );
    assert!(
        matches!(&s.handle(now(0),Event::Preference(PreferenceOp::RecallPreset{slot:8}))[..],[Effect::Recall(b)] if *b==bounds)
    );
    let red: BTreeMap<_, _> = [(ColorPart::Accent, Paint::Solid(Rgb(0xAA_20_33)))].into();
    let theme = |s: &mut Store, theme| {
        let change = Change::ThemeId(theme);
        s.handle(now(0), Event::Preference(PreferenceOp::Edit { change }));
    };
    let change = Change::Colors(red.clone());
    s.handle(now(0), Event::Preference(PreferenceOp::Edit { change }));
    theme(&mut s, Theme::Chevrons);
    s.handle(
        now(0),
        Event::Preference(PreferenceOp::SaveLook { slot: 8 }),
    );
    theme(&mut s, Theme::White);
    let change = Change::Colors(BTreeMap::new());
    s.handle(now(0), Event::Preference(PreferenceOp::Edit { change }));
    let recall = Event::Preference(PreferenceOp::RecallPreset { slot: 8 });
    assert!(matches!(&s.handle(now(0), recall)[..], [Effect::Recall(b), ..] if *b == bounds));
    assert_eq!(s.settings().appearance.theme_id, Theme::Chevrons);
    assert_eq!(s.settings().appearance.colors, red);
    s.handle(
        now(0),
        Event::Preference(PreferenceOp::ClearPreset { slot: 8 }),
    );
    let recall = Event::Preference(PreferenceOp::RecallPreset { slot: 8 });
    assert!(
        matches!(&s.handle(now(0), recall)[..], [Effect::Rejected(f)] if f.code == Code::Unavailable)
    );
    for op in [PreferenceOp::ResetDefaults, PreferenceOp::ResetLayout] {
        s.handle(now(0), Event::Preference(op));
    }
    assert!(s.settings().setup.onboarded);
    assert_eq!(s.settings().window.bounds, bounds);
    assert_eq!(s.settings().shortcuts, Shortcuts::default());
    let l = s.projection(vec![]).layout.unwrap();
    assert!(l.ignored_senders.contains("peer"));
    assert_eq!(l.recent_emoji.len(), 2);
}

#[test]
fn unrelated_writes_leave_start_at_login_unset() {
    use crate::desktop::autostart::Package;
    let dir = TestDir::new();
    let mut store = load(&dir.0, 0);
    assert_eq!(
        Package::StandaloneImage.desired(store.settings().desktop.auto_launch),
        Some(false)
    );
    let (_, write) = save(store.handle(now(0), edit(Change::ShowHints(false))));
    write.save(&dir.0).unwrap();
    let mut store = load(&dir.0, 1);
    assert_eq!(store.settings().desktop.auto_launch, None);
    for choice in [true, false] {
        let desktop = Desktop {
            auto_launch: Some(choice),
            ..store.settings().desktop
        };
        let (_, write) = save(store.handle(now(2), Event::Desktop(desktop)));
        write.save(&dir.0).unwrap();
        store = load(&dir.0, 3);
        assert_eq!(store.settings().desktop.auto_launch, Some(choice));
    }
}
