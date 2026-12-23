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
        normalize("Meta+Alt++").unwrap(),
        "CommandOrControl+Alt+Shift+="
    );
    assert_eq!(
        normalize("Shift+Ctrl+ArrowUp").unwrap(),
        "CommandOrControl+Shift+Up"
    );
    for key in [
        "Escape", "Alt", "Ctrl+", "Dead", "F25", "Pause", "Power", "CapsLock",
    ] {
        assert!(normalize(key).is_err());
    }
    let settings = Shortcuts::default();
    assert_eq!(
        validate(&settings, &binding("e")).unwrap_err().code,
        Code::Warning
    );
    assert_eq!(
        validate(&settings, &binding("shift+f2")).unwrap_err().owner,
        Some(BindingTarget::Preset(2))
    );
    assert_eq!(validate(&settings, &binding("")).unwrap(), "");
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
    let press = |generation, pressed| Event::Input {
        generation,
        pressed,
    };
    assert!(m.handle(now(3), press(op.generation, true)).is_empty());
    assert_eq!(
        m.handle(now(3), press(new.generation, true)),
        [Effect::Fire(FOCUS)]
    );
    assert!(m.handle(now(500), press(new.generation, true)).is_empty());
    m.handle(now(501), press(new.generation, false));
    assert_eq!(
        m.handle(now(502), press(new.generation, true)),
        [Effect::Fire(FOCUS)]
    );
    m.handle(now(503), press(new.generation, false));
    assert!(m.handle(now(504), press(new.generation, true)).is_empty());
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
