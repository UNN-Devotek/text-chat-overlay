use super::*;

const FOCUS: BindingTarget = BindingTarget::Action(Action::Focus);
fn now(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}
fn scope(foreground: Foreground) -> Availability {
    Availability {
        foreground,
        tray: true,
        reserved: BTreeSet::new(),
    }
}
fn binding(key: &str) -> Binding {
    Binding {
        action: FOCUS,
        keybind: key.into(),
        accepted: false,
    }
}

#[test]
fn normalizes_physical_aliases_and_checks_empty_slots() {
    assert_eq!(
        bindings::normalize("Meta+Alt++").unwrap(),
        "CommandOrControl+Alt+Shift+="
    );
    assert_eq!(
        bindings::normalize("Shift+Ctrl+ArrowUp").unwrap(),
        "CommandOrControl+Shift+Up"
    );
    for key in [
        "Escape", "Alt", "Ctrl+", "Dead", "F25", "Pause", "Power", "CapsLock",
    ] {
        assert!(bindings::normalize(key).is_err());
    }
    let settings = Shortcuts::default();
    assert_eq!(
        bindings::plan(&settings, vec![binding("e")])
            .unwrap_err()
            .code,
        Code::Warning
    );
    assert_eq!(
        bindings::plan(&settings, vec![binding("shift+f2")])
            .unwrap_err()
            .owner,
        Some(BindingTarget::Preset(2))
    );
    let cleared = bindings::plan(&settings, vec![binding("")]).unwrap();
    assert_eq!(cleared.keybinds[&Action::Focus], "");
}

fn manager() -> Manager {
    let mut settings = Shortcuts::default();
    for (a, key) in &mut settings.keybinds {
        if *a != Action::Focus {
            key.clear();
        }
    }
    Manager::new(settings, scope(Foreground::Game))
}

fn operation(effects: &[Effect]) -> Operation {
    effects
        .iter()
        .find_map(|e| {
            if let Effect::Apply(op) = e {
                Some(op.clone())
            } else {
                None
            }
        })
        .unwrap()
}

#[test]
fn stale_grab_is_released_before_restoring_after_capture() {
    let mut m = manager();
    let op = operation(&m.handle(now(0), Event::Availability(scope(Foreground::Game))));
    assert_eq!(op.key, "Insert");
    assert!(
        m.handle(now(0), Event::Binding(BindingOp::Begin { action: FOCUS }))
            .is_empty()
    );
    let release = operation(&m.handle(now(0), Event::Completed(op.generation, Ok(()))));
    assert!(!release.register);
    assert!(
        m.handle(now(1), Event::Completed(op.generation, Ok(())))
            .is_empty()
    );
    m.handle(now(1), Event::Completed(release.generation, Ok(())));
    let new = operation(&m.handle(now(2), Event::Binding(BindingOp::Cancel)));
    m.handle(now(2), Event::Completed(new.generation, Ok(())));
    let mut press = |ms, generation| m.handle(now(ms), Event::Pressed(generation));
    assert!(press(3, op.generation).is_empty());
    assert_eq!(press(3, new.generation), [Effect::Fire(FOCUS)]);
    assert!(press(252, new.generation).is_empty());
    assert_eq!(press(253, new.generation), [Effect::Fire(FOCUS)]);
}

#[test]
fn replacement_failure_rolls_back_and_reports_broken_restoration() {
    let mut m = manager();
    let op = operation(&m.handle(
        now(0),
        Event::Binding(BindingOp::Commit {
            binding: binding("F9"),
        }),
    ));
    let restore =
        operation(&m.handle(now(1), Event::Completed(op.generation, Err(Code::Conflict))));
    assert_eq!(restore.key, "Insert");
    let effects = m.handle(
        now(2),
        Event::Completed(restore.generation, Err(Code::Native)),
    );
    assert_eq!(
        effects,
        [
            Effect::Failed(FOCUS, Code::Native),
            Effect::Finished(Err(Code::Conflict.into())),
            Effect::Idle
        ]
    );
    assert_eq!(m.keys()[0].status, KeyStatus::Unavailable);
}

#[test]
fn keys_that_type_text_pause_while_the_overlay_has_the_focus() {
    for (key, registered) in [
        ("Shift+G", false),
        ("Shift+Space", false),
        ("Numpad5", false),
        ("Ctrl+G", true),
        ("Alt+Numpad5", true),
        ("F8", true),
    ] {
        let mut settings = Shortcuts::default();
        let key = bindings::normalize(key).unwrap();
        settings.keybinds.insert(Action::Focus, key.clone());
        let m = Manager::new(settings, scope(Foreground::Overlay));
        assert_eq!(m.desired().contains_key(&FOCUS), registered, "{key}");
    }
}

#[test]
fn deferred_binding_avoids_typing_but_recovers_without_tray() {
    let mut m = manager();
    m.handle(now(0), Event::Availability(scope(Foreground::Overlay)));
    let op = m.flight.clone().unwrap();
    m.handle(now(0), Event::Completed(op.generation, Ok(())));
    let release = operation(&m.handle(
        now(1),
        Event::Binding(BindingOp::Commit {
            binding: binding("x"),
        }),
    ));
    assert!(!release.register);
    m.handle(now(2), Event::Completed(release.generation, Ok(())));
    assert_eq!(m.keys()[0].status, KeyStatus::Pending);
    let op = operation(&m.handle(
        now(3),
        Event::Availability(Availability {
            tray: false,
            ..scope(Foreground::Other)
        }),
    ));
    assert_eq!(op.key, "X");
}

#[test]
fn obsolete_failure_does_not_poison_the_replacement() {
    let mut m = manager();
    let op = operation(&m.handle(now(0), Event::Availability(scope(Foreground::Game))));
    m.handle(
        now(1),
        Event::Binding(BindingOp::Commit {
            binding: binding("F10"),
        }),
    );
    let next = operation(&m.handle(now(2), Event::Completed(op.generation, Err(Code::Conflict))));
    assert_eq!(next.key, "F10");
    assert_eq!(
        m.handle(now(3), Event::Completed(next.generation, Ok(()))),
        [
            Effect::Save(binding("F10")),
            Effect::Finished(Ok(())),
            Effect::Idle
        ]
    );
}

#[test]
fn failed_commit_after_focus_loss_restores_old_key() {
    let mut m = manager();
    let op = operation(&m.handle(
        now(0),
        Event::Binding(BindingOp::Commit {
            binding: binding("F9"),
        }),
    ));
    m.handle(now(1), Event::Availability(scope(Foreground::Other)));
    assert_eq!(
        m.handle(now(2), Event::Completed(op.generation, Err(Code::Conflict))),
        [
            Effect::Failed(FOCUS, Code::Conflict),
            Effect::Finished(Err(Code::Conflict.into())),
            Effect::Idle
        ]
    );
    assert_eq!(m.keys()[0].keybind, "Insert");
}

#[test]
fn capture_interrupted_during_release_restores_grabs_and_finishes_once() {
    for explicit in [false, true] {
        let mut m = manager();
        let grab = operation(&m.handle(now(0), Event::Availability(scope(Foreground::Overlay))));
        m.handle(now(1), Event::Completed(grab.generation, Ok(())));
        let release =
            operation(&m.handle(now(2), Event::Binding(BindingOp::Begin { action: FOCUS })));
        let interrupt = if explicit {
            Event::Binding(BindingOp::Cancel)
        } else {
            Event::Availability(scope(Foreground::Game))
        };
        assert_eq!(
            m.handle(now(3), interrupt),
            [Effect::Finished(Err(Code::Cancelled.into()))]
        );
        let restored = operation(&m.handle(now(4), Event::Completed(release.generation, Ok(()))));
        assert!(restored.register);
        let mut expected = vec![Effect::Idle];
        if explicit {
            expected.insert(0, Effect::Finished(Ok(())));
        }
        assert_eq!(
            m.handle(now(5), Event::Completed(restored.generation, Ok(()))),
            expected
        );
    }
}

#[test]
fn a_capture_outlives_other_settings_but_not_the_page() {
    let mut m = manager();
    let grab = operation(&m.handle(now(0), Event::Availability(scope(Foreground::Overlay))));
    m.handle(now(0), Event::Completed(grab.generation, Ok(())));
    let release = operation(&m.handle(now(1), Event::Binding(BindingOp::Begin { action: FOCUS })));
    m.handle(now(1), Event::Completed(release.generation, Ok(())));
    let settings = Box::new(m.settings.clone());
    assert_eq!(m.handle(now(2), Event::Reload(settings)), [Effect::Idle]);
    assert!(operation(&m.handle(now(3), Event::PageExited)).register);
}

#[test]
fn shutdown_finishes_command_before_late_result() {
    let mut m = manager();
    let op = operation(&m.handle(
        now(0),
        Event::Binding(BindingOp::Commit {
            binding: binding("F9"),
        }),
    ));
    assert_eq!(
        m.handle(now(1), Event::Shutdown),
        [Effect::Finished(Err(Code::Closing.into()))]
    );
    assert_eq!(
        m.handle(now(2), Event::Completed(op.generation, Err(Code::Native))),
        [Effect::Idle]
    );
}

#[test]
fn deferred_reload_keeps_commit_and_applies_other_keys_without_reply() {
    let mut m = manager();
    let op = operation(&m.handle(
        now(0),
        Event::Binding(BindingOp::Commit {
            binding: binding("F9"),
        }),
    ));
    let mut reload = m.settings.clone();
    reload.keybinds.insert(Action::Focus, "F8".into());
    reload.keybinds.insert(Action::Settings, "F7".into());
    assert!(m.handle(now(1), Event::Reload(Box::new(reload))).is_empty());
    let effects = m.handle(now(2), Event::Completed(op.generation, Ok(())));
    let next = operation(&effects);
    assert_eq!(next.key, "F7");
    assert_eq!(
        effects,
        [
            Effect::Save(binding("F9")),
            Effect::Finished(Ok(())),
            Effect::Apply(next.clone())
        ]
    );
    assert_eq!(m.keys()[0].keybind, "F9");
    assert_eq!(
        m.handle(now(3), Event::Completed(next.generation, Ok(()))),
        [Effect::Idle]
    );
}

#[test]
fn a_taken_key_stays_marked_until_it_is_tried_again() {
    let mut manager = manager();
    let status = |manager: &Manager| {
        let keys = manager.keys();
        keys.iter().find(|key| key.action == FOCUS).unwrap().status
    };
    let game = || Event::Availability(scope(Foreground::Game));
    let first =
        operation(&manager.handle(now(0), Event::Reload(Box::new(manager.settings.clone()))));
    manager.handle(
        now(1),
        Event::Completed(first.generation, Err(Code::Conflict)),
    );
    assert_eq!(status(&manager), KeyStatus::Conflicting);
    manager.handle(now(2), Event::Availability(scope(Foreground::Other)));
    assert_eq!(status(&manager), KeyStatus::Conflicting);
    let second = operation(&manager.handle(now(3), game()));
    manager.handle(now(4), Event::Completed(second.generation, Ok(())));
    assert_eq!(status(&manager), KeyStatus::Active);
}
