use super::*;
mod native;
fn at(ms: u64) -> Now {
    Now {
        mono: Duration::from_millis(ms),
        unix_ms: 0,
    }
}
fn monitor(x: i32, scale: f64) -> Monitor {
    let physical = PhysicalRect {
        x,
        y: 0,
        width: 1920,
        height: 1080,
    };
    Monitor {
        physical,
        work: physical,
        logical_origin: (x, 0),
        scale,
    }
}
fn window(host: Host) -> Window {
    Window::new(
        host,
        vec![monitor(0, 1.), monitor(-1920, 1.5)],
        Bounds {
            x: Some(60),
            y: Some(60),
            width: 520,
            height: 500,
        },
    )
    .unwrap()
}
#[test]
fn the_first_window_leaves_the_chat_of_the_game_free() {
    let unset = Bounds {
        x: None,
        y: None,
        width: 520,
        height: 500,
    };
    let w = Window::new(Host::Windows, vec![monitor(0, 1.)], unset).unwrap();
    assert_eq!((w.bounds.x, w.bounds.y), (Some(60), Some(290)));
}
/// Moves the pointer by logical pixels from the start of the gesture.
fn drag(w: &mut Window, now: Now, dx: f64, dy: f64) -> Vec<Effect> {
    assert_eq!(
        w.handle(now, Event::Gesture(Gesture::Move)),
        [Effect::Track]
    );
    let (x, y) = (dx * w.monitor.scale, dy * w.monitor.scale);
    w.handle(now, Event::Dragged { x: 0., y: 0. });
    w.handle(now, Event::Dragged { x, y })
}
fn visible(focused: bool) -> Event {
    Event::Confirm(Status {
        visible: true,
        focused,
        minimized: false,
    })
}
#[test]
fn insert_restores_input_before_show_and_waits_for_verified_ownership() {
    let mut w = window(Host::Windows);
    w.handle(at(0), Event::Pointer(PointerMode::Manual));
    w.handle(
        at(0),
        Event::Confirm(Status {
            visible: true,
            minimized: true,
            focused: false,
        }),
    );
    let effects = w.handle(at(1), Event::Show(Show::Composer));
    let [
        Effect::Apply {
            surface: InputSurface::Whole,
            ..
        },
        Effect::Restore,
        Effect::ShowPassive,
        Effect::Topmost(true),
        Effect::Activate {
            target: Target::Overlay,
            generation,
        },
    ] = effects[..]
    else {
        panic!("{effects:?}")
    };
    assert_eq!(
        w.handle(
            at(1),
            Event::Activation {
                generation,
                result: Ok(Owner::Overlay)
            }
        ),
        [Effect::FocusWebview, Effect::FocusComposer]
    );
}
#[test]
fn return_precedes_hide_even_on_denial_and_new_activation_revokes_blur() {
    let mut w = window(Host::Linux);
    w.handle(at(0), Event::Running(true));
    w.handle(at(0), visible(true));
    let effects = w.handle(at(1), Event::Hide { explicit: true });
    let [
        Effect::Blur,
        Effect::Activate {
            target: Target::Game,
            generation,
        },
        Effect::Hide,
    ] = effects[..]
    else {
        panic!("{effects:?}")
    };
    assert_eq!(
        w.handle(
            at(2),
            Event::Activation {
                generation,
                result: Err(WindowError::Denied)
            }
        ),
        [Effect::ActivationFailed(Target::Game, WindowError::Denied)]
    );
    w.handle(at(50), Event::Show(Show::Composer));
    assert!(w.handle(at(101), Event::Deadline).is_empty());
    assert!(
        w.handle(
            at(102),
            Event::Activation {
                generation,
                result: Ok(Owner::Game)
            }
        )
        .is_empty()
    );
    assert_eq!(w.handle(at(500), Event::Deadline), [Effect::Observe]);
    assert_eq!(
        w.handle(at(550), Event::Deadline),
        [Effect::ActivationFailed(
            Target::Overlay,
            WindowError::TimedOut
        )]
    );
}
#[test]
fn input_guard_expires_and_modal_overrides_manual() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::GameForeground(true));
    w.handle(at(0), Event::Show(Show::Composer));
    assert_eq!(w.surface(), InputSurface::Whole);
    w.handle(at(800), Event::Deadline);
    assert_eq!(w.surface(), InputSurface::Empty);
    w.handle(at(801), Event::Panel(Panel::Settings));
    w.handle(at(802), Event::ToggleManual);
    assert_eq!(w.surface(), InputSurface::Whole);
    w.handle(at(803), Event::Panel(Panel::None));
    assert!(!w.focusable);
    assert_eq!(w.surface(), InputSurface::Empty)
}
#[test]
fn a_page_without_a_size_is_ready_and_measures_again() {
    let mut w = window(Host::Linux);
    let layout = |generation, width, height| {
        Event::Layout(Measurement {
            generation,
            width,
            height,
            regions: vec![],
            context: types::InputContext::Normal,
        })
    };
    let effects = w.handle(at(0), layout(w.generation, 0., 0.));
    assert!(effects.contains(&Effect::Ready) && !effects.contains(&Effect::Remeasure));
    let effects = w.handle(at(1), layout(w.generation, 260., 0.));
    assert!(effects.contains(&Effect::Remeasure));
}
#[test]
fn hover_rounds_outward_and_rejects_invalid_layout() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::Pointer(PointerMode::Automatic));
    let layout = |generation, x| {
        Event::Layout(Measurement {
            generation,
            width: 260.,
            height: 250.,
            regions: vec![types::Rect {
                x,
                y: 0.25,
                width: 1.,
                height: 1.,
            }],
            context: types::InputContext::Normal,
        })
    };
    let effects = w.handle(at(0), layout(w.generation, 1.25));
    let [Effect::Ready, Effect::Apply { generation, .. }] = effects[..] else {
        panic!()
    };
    assert_eq!(
        w.surface(),
        InputSurface::Regions(vec![PhysicalRect {
            x: 2,
            y: 0,
            width: 3,
            height: 3
        }])
    );
    w.handle(
        at(1),
        Event::Applied {
            generation,
            success: false,
        },
    );
    assert!(matches!(
        w.handle(at(2), layout(w.generation, 1.25))[..],
        [Effect::Apply { .. }]
    ));
    assert!(
        w.handle(at(3), layout(w.generation, f64::NAN))
            .contains(&Effect::Remeasure)
    );
    assert_eq!(w.surface(), InputSurface::Empty);
}
#[test]
fn interrupted_collapse_and_native_minimum_preserve_expanded_height() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::Collapse(62));
    let stale = w.collapse;
    w.handle(at(1), Event::Wake);
    w.handle(at(2), Event::Collapse(30));
    assert!(w.handle(at(3), Event::Settled(stale)).is_empty());
    w.handle(at(4), Event::Settled(w.collapse));
    assert_eq!(w.bounds.height, 30);
    assert_eq!(w.expanded_bounds().height, 500);
    assert_eq!(w.handle(at(504), Event::Deadline), [Effect::Observe]);
    w.handle(
        at(800),
        Event::Observed {
            rect: PhysicalRect {
                height: 80,
                ..w.placement()
            },
            maximized_or_snapped: false,
        },
    );
    assert_eq!(w.next_deadline(), Some(at(860).mono));
    assert!(
        w.handle(at(860), Event::Deadline)
            .contains(&Effect::Place(w.placement()))
    );
    let effects = w.handle(at(861), Event::Expand);
    assert_eq!(w.bounds.height, 500);
    let places = effects.iter().filter(|e| matches!(e, Effect::Place(_)));
    assert_eq!(places.count(), 1);
}
#[test]
fn a_fully_hidden_window_keeps_its_size_and_wakes_anywhere_in_its_place() {
    for pointer in [PointerMode::Normal, PointerMode::Automatic] {
        let mut w = window(Host::Linux);
        w.handle(at(0), visible(false));
        w.handle(at(0), Event::Pointer(pointer));
        w.handle(at(0), Event::Collapse(1));
        let folded = w.handle(at(1), Event::Settled(w.collapse));
        assert_eq!((w.mode, w.bounds.height), (WindowMode::Collapsed, 500));
        assert_eq!(w.surface(), InputSurface::Whole);
        let expanded = w.handle(at(900), Event::Expand);
        let moves = |e: &Effect| matches!(e, Effect::Place(_));
        assert!(!folded.iter().chain(&expanded).any(moves));
        assert_eq!(w.mode, WindowMode::Expanded);
    }
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::GameForeground(true));
    w.handle(at(0), Event::Collapse(1));
    w.handle(at(900), Event::Settled(w.collapse));
    assert_eq!(w.surface(), InputSurface::Empty);
}
#[test]
fn the_strip_has_the_height_of_the_row_on_a_desktop_with_a_text_scale() {
    for (text_scale, page, expected) in [(1., 28, 28), (1.25, 28, 35)] {
        let mut w = window(Host::Linux);
        w.handle(at(0), visible(false));
        let client = w.client();
        let viewport = |physical: u32| f64::from(physical) / w.monitor.scale / text_scale;
        let measured = Measurement {
            width: viewport(client.width),
            height: viewport(client.height),
            generation: w.generation,
            regions: vec![],
            context: types::InputContext::Normal,
        };
        w.handle(at(0), Event::Layout(measured));
        w.handle(at(0), Event::Collapse(page));
        w.handle(at(1), Event::Settled(w.collapse));
        assert_eq!(w.bounds.height, expected);
    }
}
#[test]
fn a_panel_never_changes_the_size_or_position() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    let before = w.placement();
    for panel in [Panel::Settings, Panel::None, Panel::Settings] {
        let effects = w.handle(at(0), Event::Panel(panel));
        assert!(!effects.iter().any(|e| matches!(e, Effect::Place(_))));
        assert_eq!(w.placement(), before);
    }
    w.handle(at(0), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    drag(&mut w, at(0), 0.4, 0.);
    assert_eq!(w.saved.x, Some(60));
    drag(&mut w, at(0), 0.6, 0.);
    w.handle(at(0), Event::Gesture(Gesture::End));
    assert_eq!(w.saved.x, Some(61));
    assert_eq!(w.saved.height, 500);
    w.handle(
        at(1),
        Event::Preset(Bounds {
            x: Some(-1820),
            y: Some(40),
            width: 600,
            height: 400,
        }),
    );
    w.handle(at(2), Event::Panel(Panel::None));
    assert_eq!(
        w.placement(),
        PhysicalRect {
            x: -1770,
            y: 60,
            width: 900,
            height: 600
        }
    );
    assert_eq!(w.bounds.height, 400);
}
#[test]
fn a_reset_centers_the_default_size_on_the_present_monitor() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    let odd = Bounds {
        x: Some(-1900),
        y: Some(5),
        width: 900,
        height: 300,
    };
    w.handle(at(1), Event::Preset(odd));
    let effects = w.handle(at(2), Event::Reset);
    let centered = Bounds {
        x: Some(-1540),
        y: Some(110),
        width: 520,
        height: 500,
    };
    assert_eq!((w.bounds, w.saved), (centered, centered));
    assert!(effects.contains(&Effect::Place(w.placement())));
    assert!(effects.contains(&Effect::Persist(centered)));
}
#[test]
fn a_refused_size_answers_after_the_size_it_replaces() {
    let mut w = window(Host::Linux);
    let size = |width| Event::Size { width, height: 400 };
    w.handle(at(0), size(400));
    let refused = w.handle(at(1), size(0));
    assert_eq!(
        refused[..],
        [Effect::SizeResult(None), Effect::SizeResult(None)]
    );
    assert!(w.size.is_none());
}
#[test]
fn size_persists_only_observed_bounds_and_rejects_late_readback() {
    let mut w = window(Host::Linux);
    let size = Event::Size {
        width: 1,
        height: 1,
    };
    assert!(matches!(
        w.handle(at(0), size)[..],
        [Effect::Place(PhysicalRect {
            width: 320,
            height: 280,
            ..
        })]
    ));
    assert_eq!(w.saved.height, 500);
    let [Effect::Readback(generation)] = w.handle(at(250), Event::Deadline)[..] else {
        panic!()
    };
    let actual = PhysicalRect {
        width: 321,
        height: 281,
        ..w.placement()
    };
    w.handle(
        at(251),
        Event::Readback {
            generation,
            rect: Some(actual),
        },
    );
    assert_eq!(w.saved.height, 281);
    assert!(
        w.handle(
            at(252),
            Event::Readback {
                generation,
                rect: None
            }
        )
        .is_empty()
    );
}
#[test]
fn output_reconciliation_withdraws_stale_probes_and_ambiguous_intersections() {
    let mut w = window(Host::Linux);
    w.handle(at(0), Event::Running(true));
    let old = w.probe;
    w.handle(at(1), Event::Probe);
    let result = |generation| Event::Output {
        generation,
        game_origin: Some((0, 0)),
    };
    assert!(w.handle(at(2), result(old)).is_empty());
    assert_eq!(
        w.handle(at(3), result(w.probe)),
        [Effect::SharedOutput(Some(true)), Effect::Reconcile(true)]
    );
    assert!(matches!(
        w.handle(at(4), Event::Probe)[..],
        [Effect::Reconcile(false), Effect::Probe(_)]
    ));
    assert_eq!(w.handle(at(5), result(w.probe)), [Effect::Reconcile(true)]);
    assert_eq!(
        geometry::shared(
            &w.monitors,
            (0, 0),
            PhysicalRect {
                x: -100,
                y: 0,
                width: 200,
                height: 200
            }
        ),
        None
    );
}

#[test]
fn incidental_drift_snap_and_hot_unplug_preserve_ordinary_geometry() {
    let mut w = window(Host::Windows);
    let observe = |x, width, maximized_or_snapped| Event::Observed {
        rect: PhysicalRect {
            x,
            y: 0,
            width,
            height: 500,
        },
        maximized_or_snapped,
    };
    w.handle(at(0), observe(30, 522, false));
    assert_eq!(w.saved.width, 520);
    assert_eq!(w.saved.x, Some(30));
    w.handle(at(1), observe(0, 1920, true));
    assert_eq!(w.saved.width, 520);
    assert_eq!(w.saved.x, Some(30));
    w.handle(at(2), observe(30, 520, false));
    let mut small = monitor(-1920, 1.);
    small.work.width = 300;
    small.work.height = 200;
    w.handle(at(3), Event::Monitors(vec![small]));
    assert_eq!(
        w.bounds,
        Bounds {
            x: Some(-1920),
            y: Some(0),
            width: 300,
            height: 200
        }
    );
}
#[test]
fn passive_show_and_unfocused_hide_never_request_activation() {
    let mut w = window(Host::Windows);
    w.handle(at(0), Event::Running(true));
    let effects = w.handle(at(1), Event::Show(Show::Passive));
    assert!(matches!(
        effects[..],
        [
            Effect::Apply { .. },
            Effect::ShowPassive,
            Effect::Topmost(true)
        ]
    ));
    w.handle(at(2), visible(false));
    assert_eq!(
        w.handle(at(3), Event::Hide { explicit: true }),
        [Effect::Hide]
    );
}
