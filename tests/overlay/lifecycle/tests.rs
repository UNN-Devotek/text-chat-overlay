use super::*;
fn at(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}
fn start(setup: bool) -> Event {
    Event::Start { setup, tray: true }
}
fn game(on: bool) -> Event {
    Event::Game(Ok(GameSample {
        pids: if on { vec![1] } else { vec![] },
        input_grab: None,
    }))
}
fn visible(on: bool) -> Event {
    Event::Window(Status {
        visible: on,
        ..Default::default()
    })
}
#[test]
fn presence_errors_break_streak_and_hidden_game_maintains_demand() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [
        start(false),
        game(true),
        Event::Game(Err(DetectionError::Incomplete)),
        game(true),
    ] {
        l.handle(at(0), event);
        assert!(!l.running())
    }
    let effects = l.handle(at(0), game(true));
    assert!(effects.contains(&Effect::SocketDemand(true)));
    l.handle(at(1), visible(true));
    l.handle(at(2), Event::Hide);
    l.handle(at(2), visible(false));
    l.handle(at(20002), Event::Deadline);
    assert!(l.demand());
    for _ in 0..2 {
        l.handle(at(21000), game(false));
        assert!(l.running())
    }
    assert!(
        l.handle(at(22000), game(false))
            .contains(&Effect::SocketDemand(false))
    );
    assert!(l.user_hidden);
    l.handle(at(23000), game(true));
    l.handle(at(24000), game(true));
    assert!(!l.user_hidden);
}
#[test]
fn a_resident_overlay_stays_open_and_connected_without_the_game() {
    for host in [Host::Linux, Host::Windows] {
        let mut l = Lifecycle::new(host);
        for event in [start(false), game(true), game(true), visible(true)] {
            l.handle(at(0), event);
        }
        l.handle(at(1), Event::Resident(true));
        for _ in 0..3 {
            let effects = l.handle(at(2), game(false));
            assert!(!effects.iter().any(|effect| matches!(
                effect,
                Effect::Window(Window::Hide { .. }) | Effect::SocketDemand(_)
            )));
        }
        assert!(!l.running());
        l.handle(at(3), Event::Hide);
        l.handle(at(3), visible(false));
        l.handle(at(20003), Event::Deadline);
        assert!(l.demand());
        let shown = l.handle(at(20004), Event::TrayShow);
        assert!(shown.contains(&Effect::Window(Window::Show(Show::Active))));
        l.handle(at(20005), visible(true));
        let ended = l.handle(at(20006), Event::Resident(false));
        assert!(ended.contains(&Effect::Window(Window::Hide { explicit: false })));
        l.handle(at(20007), visible(false));
        assert!(
            l.handle(at(40007), Event::Deadline)
                .contains(&Effect::SocketDemand(false))
        );
    }
}
#[test]
fn closing_setup_hides_the_overlay_until_the_next_recovery() {
    let mut l = Lifecycle::new(Host::Linux);
    l.handle(at(0), start(true));
    l.handle(at(1), visible(true));
    let closed = l.handle(at(2), Event::Panel(Panel::None));
    assert!(closed.contains(&Effect::Window(Window::Hide { explicit: true })));
    assert_eq!(l.phase(), Phase::Setup);
    l.handle(at(2), visible(false));
    let shown = l.handle(at(3), Event::TrayShow);
    assert!(shown.contains(&Effect::Window(Window::Show(Show::Active))));
}
#[test]
fn the_settings_shortcut_closes_settings_that_are_on_screen() {
    let mut l = Lifecycle::new(Host::Linux);
    l.handle(at(0), start(false));
    let mut panel = |on| {
        l.handle(at(1), visible(on));
        let key = Event::Shortcut(BindingTarget::Action(Action::Settings));
        let effects = l.handle(at(2), key);
        effects.into_iter().find_map(|effect| match effect {
            Effect::Window(Window::Panel(panel)) => Some(panel),
            _ => None,
        })
    };
    assert_eq!(panel(true), Some(Panel::Settings));
    assert_eq!(panel(false), Some(Panel::Settings));
    assert_eq!(panel(true), Some(Panel::None));
    assert_eq!(panel(true), Some(Panel::Settings));
}
#[test]
fn grace_is_confirmed_and_never_extended() {
    let mut l = Lifecycle::new(Host::Windows);
    l.handle(at(0), start(false));
    l.handle(at(0), Event::Focus);
    assert!(!l.demand());
    l.handle(at(0), visible(true));
    l.handle(at(1), visible(false));
    l.handle(at(10001), visible(false));
    assert_eq!(l.next_deadline(), Some(at(20001).mono));
    l.handle(at(20000), visible(true));
    assert!(l.handle(at(20001), Event::Deadline).is_empty());
    assert!(l.demand());
    l.handle(at(21000), visible(false));
    assert_eq!(
        l.handle(at(41000), Event::Deadline),
        [Effect::SocketDemand(false)]
    );
}
#[test]
fn linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide() {
    let mut l = Lifecycle::new(Host::Linux);
    let other = || Event::Foreground(Ok(Owner::Other));
    for event in [
        start(false),
        Event::Detection(true),
        game(true),
        game(true),
        visible(true),
        Event::Foreground(Ok(Owner::Unidentified)),
        Event::SharedOutput(Some(true)),
        other(),
        Event::Foreground(Err(WindowError::TimedOut)),
        other(),
    ] {
        l.handle(at(0), event);
    }
    assert_eq!(l.intent(), Intent::Inactive);
    assert!(
        l.handle(at(1), other())
            .contains(&Effect::Window(Window::Hide { explicit: false }))
    );
    l.handle(at(2), visible(false));
    l.handle(at(3), Event::Hide);
    l.handle(at(4), Event::Mention);
    assert!(l.user_hidden);
    l.handle(at(5), Event::Foreground(Ok(Owner::Game)));
    assert_eq!(l.intent(), Intent::Hidden);
    assert_eq!(
        l.handle(at(6), Event::Mention),
        [Effect::Window(Window::Show(Show::Passive))]
    );
    assert!(!l.user_hidden);
}
#[test]
fn on_linux_only_a_game_in_front_on_the_same_output_owns_the_pointer() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [start(false), Event::Detection(true), game(true), game(true)] {
        l.handle(at(0), event);
    }
    for (owner, shared, expected) in [
        (Owner::Game, None, true),
        (Owner::Game, Some(true), true),
        (Owner::Game, Some(false), false),
        (Owner::Unidentified, Some(true), false),
        (Owner::Other, Some(true), false),
    ] {
        l.handle(at(1), Event::SharedOutput(shared));
        l.handle(at(1), Event::Foreground(Ok(owner)));
        assert_eq!(l.game_owns_pointer(), expected, "{owner:?} {shared:?}");
    }
}
#[test]
fn a_mention_wakes_a_shown_overlay_without_showing_it_again() {
    let mut l = Lifecycle::new(Host::Windows);
    for event in [start(false), game(true), game(true), visible(true)] {
        l.handle(at(0), event);
    }
    l.handle(at(1), Event::Focus);
    assert_eq!(
        l.handle(at(2), Event::Mention),
        [Effect::Window(Window::Wake)]
    );
    assert_eq!(l.intent(), Intent::Active);
}
#[test]
fn setup_handoff_throttles_denials_but_allows_direct_recovery() {
    let mut l = Lifecycle::new(Host::Windows);
    l.handle(at(0), Event::SecondLaunch);
    assert!(
        l.handle(at(0), start(true))
            .contains(&Effect::Window(Window::Show(Show::Active)))
    );
    l.handle(at(0), visible(true));
    l.handle(at(0), Event::Setup(false));
    assert_eq!(l.intent(), Intent::Hidden);
    assert!(!l.user_hidden);
    l.handle(at(0), visible(false));
    assert_eq!(l.handle(at(0), Event::TrayShow), [Effect::GameRequired]);
    assert!(l.handle(at(7999), Event::TrayShow).is_empty());
    assert_eq!(
        l.handle(at(8000), Event::Focus),
        [Effect::Window(Window::Show(Show::Composer))]
    );
    l.handle(at(8001), visible(true));
    l.handle(at(8002), game(false));
    assert_eq!(l.intent(), Intent::Active);
}
#[test]
fn stale_windows_foreground_releases_keys_without_hiding() {
    let mut l = Lifecycle::new(Host::Windows);
    l.handle(at(0), start(false));
    l.handle(at(0), Event::Focus);
    l.handle(at(0), Event::Foreground(Ok(Owner::Game)));
    l.handle(at(3999), Event::Foreground(Err(WindowError::Denied)));
    assert_eq!(l.shortcuts(), Shortcuts::Game);
    l.handle(at(4000), Event::Deadline);
    assert_eq!(l.shortcuts(), Shortcuts::Off);
    assert_eq!(l.intent(), Intent::Active);
    let lost = l.handle(at(4001), Event::Tray(false));
    assert_eq!(lost, [Effect::Shortcuts(Shortcuts::Summon)]);
    let restored = l.handle(at(4002), Event::Tray(true));
    assert_eq!(restored, [Effect::Shortcuts(Shortcuts::Off)]);
}
#[test]
fn quit_during_grace_is_terminal() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [start(true), visible(true), visible(false)] {
        l.handle(at(0), event);
    }
    let effects = l.handle(at(1), Event::Quit);
    assert_eq!(
        effects,
        [
            Effect::Window(Window::Shutdown),
            Effect::SaveExpandedAndFlush,
            Effect::StopWorkers,
            Effect::Shortcuts(Shortcuts::Off),
            Effect::ReleaseHooks,
            Effect::SocketDemand(false),
            Effect::RestorePanelsAndPin,
            Effect::RemoveStacking {
                budget: Duration::from_secs(5)
            },
            Effect::FlushDiagnostics,
            Effect::DisposeTray
        ]
    );
    assert_eq!(l.next_deadline(), None);
    for event in [game(true), Event::Deadline, Event::Quit] {
        assert!(l.handle(at(30000), event).is_empty())
    }
}

#[test]
fn startup_records_samples_without_showing_until_ready() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [
        Event::Context(InputContext::Capture),
        Event::Detection(true),
        game(true),
        game(true),
        Event::SharedOutput(Some(true)),
        Event::Foreground(Ok(Owner::Other)),
    ] {
        assert!(
            !l.handle(at(0), event)
                .iter()
                .any(|e| matches!(e, Effect::Window(Window::Show(_))))
        );
    }
    assert!(l.running() && l.demand());
    l.handle(at(1), start(false));
    assert_eq!(l.intent(), Intent::Hidden);
    assert!(
        l.handle(at(2), Event::Foreground(Ok(Owner::Game)))
            .contains(&Effect::Window(Window::Show(Show::Passive)))
    );
    assert_eq!(l.shortcuts(), Shortcuts::Off);
}
#[test]
fn known_game_owner_prevents_flash_on_launch_or_detection_ready() {
    for late in [true, false] {
        let mut l = Lifecycle::new(Host::Linux);
        for event in [
            start(false),
            Event::Detection(!late),
            Event::Foreground(Ok(Owner::Game)),
            game(true),
            game(true),
            visible(true),
            Event::SharedOutput(Some(true)),
            Event::Detection(true),
        ] {
            assert!(
                !l.handle(at(0), event)
                    .contains(&Effect::Window(Window::Hide { explicit: false }))
            );
        }
        assert_eq!(l.intent(), Intent::Inactive);
    }
}
#[test]
fn an_unknown_owner_shows_the_overlay_until_the_first_sample() {
    for (owner, intent) in [
        (Owner::Game, Intent::Inactive),
        (Owner::Other, Intent::Hidden),
    ] {
        let mut l = Lifecycle::new(Host::Linux);
        for event in [
            start(false),
            Event::Detection(true),
            game(true),
            game(true),
            visible(true),
            Event::SharedOutput(Some(true)),
        ] {
            l.handle(at(0), event);
        }
        assert_eq!(l.intent(), Intent::Inactive);
        l.handle(at(1), Event::Foreground(Ok(owner)));
        assert_eq!(l.intent(), intent);
    }
}
#[test]
fn restored_focus_reverses_an_unconfirmed_hide() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [
        start(false),
        Event::Detection(true),
        game(true),
        game(true),
        visible(true),
        Event::SharedOutput(Some(true)),
        Event::Foreground(Ok(Owner::Other)),
    ] {
        l.handle(at(0), event);
    }
    assert_eq!(l.intent(), Intent::Hidden);
    assert!(
        l.handle(at(1), Event::Foreground(Ok(Owner::Game)))
            .contains(&Effect::Window(Window::Show(Show::Passive)))
    );
    l.handle(at(2), visible(false));
    assert_eq!(l.intent(), Intent::Inactive);
}
#[test]
fn unchanged_eligibility_does_not_restore_minimized_chat() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [
        start(false),
        Event::Detection(true),
        Event::Foreground(Ok(Owner::Game)),
        game(true),
        game(true),
        Event::Window(Status {
            visible: true,
            minimized: true,
            focused: false,
        }),
    ] {
        l.handle(at(0), event);
    }
    assert!(l.handle(at(1), Event::SharedOutput(Some(true))).is_empty());
}
#[test]
fn a_late_sample_of_the_previous_game_does_not_hide_the_overlay() {
    let mut l = Lifecycle::new(Host::Linux);
    for event in [
        start(false),
        Event::Detection(true),
        game(true),
        game(true),
        game(false),
        game(false),
        game(false),
        Event::Foreground(Ok(Owner::Other)),
        game(true),
        game(true),
        visible(true),
        Event::SharedOutput(Some(true)),
    ] {
        l.handle(at(0), event);
    }
    assert_eq!(l.intent(), Intent::Inactive);
}
