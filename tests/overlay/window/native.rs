use super::*;
fn observed(rect: PhysicalRect) -> Event {
    Event::Observed {
        rect,
        maximized_or_snapped: false,
    }
}
#[test]
fn taskbar_restore_raises_and_requests_new_hover_layout_once() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::Pointer(PointerMode::Automatic));
    w.handle(
        at(1),
        Event::Confirm(Status {
            visible: true,
            minimized: true,
            focused: false,
        }),
    );
    let effects = w.handle(at(2), visible(false));
    assert!(effects.contains(&Effect::Topmost(true)));
    assert!(effects.contains(&Effect::Remeasure));
    assert!(w.handle(at(3), visible(false)).is_empty());
}
#[test]
fn native_drag_clamps_only_after_release() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    w.handle(at(0), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    let rect = PhysicalRect {
        x: -1800,
        y: 990,
        width: 600,
        height: 480,
    };
    assert!(w.handle(at(1), observed(rect)).is_empty());
    let effects = w.handle(at(2), Event::Gesture(Gesture::End));
    let placed = w.placement();
    assert!(effects.contains(&Effect::Place(placed)));
    assert_eq!((placed.width, placed.height), (780, 750));
    assert_eq!(placed.y + placed.height as i32, 1080);
}
#[test]
fn a_captured_resize_holds_the_opposite_edges_and_is_saved() {
    let resize = |edge, dx, dy| {
        let mut w = window(Host::Windows);
        w.handle(at(0), visible(true));
        let effects = w.handle(at(0), Event::Gesture(Gesture::Begin { edge }));
        assert!(effects.contains(&Effect::Begin(GestureMode::Captured)));
        drag(&mut w, at(1), dx, dy);
        w.handle(at(2), Event::Gesture(Gesture::End));
        assert_eq!(w.saved, w.bounds);
        let b = w.bounds;
        (b.x.unwrap(), b.y.unwrap(), b.width, b.height)
    };
    assert_eq!(resize(Edge::Se, 60., 40.), (60, 60, 580, 540));
    assert_eq!(resize(Edge::Nw, -30., -20.), (30, 40, 550, 520));
    assert_eq!(resize(Edge::W, 900., 50.), (260, 60, 320, 500));
    assert_eq!(resize(Edge::N, 50., 900.), (60, 280, 520, 280));
    // An edge stops at the work area, also next to another monitor.
    assert_eq!(resize(Edge::Se, 50., 900.), (60, 60, 570, 1020));
    assert_eq!(resize(Edge::Nw, -300., -90.), (0, 0, 580, 560));
}
#[test]
fn a_resize_of_a_maximized_window_starts_at_its_current_size() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    let maximized = Event::Observed {
        rect: monitor(0, 1.).physical,
        maximized_or_snapped: true,
    };
    w.handle(at(1), maximized);
    w.handle(at(2), Event::Gesture(Gesture::Begin { edge: Edge::W }));
    drag(&mut w, at(3), 100., 0.);
    w.handle(at(4), Event::Gesture(Gesture::End));
    let b = w.bounds;
    assert_eq!(
        (b.x, b.y, b.width, b.height),
        (Some(100), Some(0), 1820, 1080)
    );
    assert_eq!(w.saved, b);
}
#[test]
fn a_resize_with_an_open_panel_stays_after_it_closes() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(at(0), Event::Panel(Panel::Settings));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    drag(&mut w, at(2), 40., -90.);
    w.handle(at(3), Event::Gesture(Gesture::End));
    w.handle(at(4), Event::Panel(Panel::None));
    assert_eq!((w.bounds.width, w.bounds.height), (560, 410));
    assert_eq!(w.saved, w.bounds);
}
#[test]
fn collapsed_move_keeps_origin_and_native_minimum_does_not_loop() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::Collapse(30));
    let effects = w.handle(at(1), Event::Settled(w.collapse));
    let (width, strip) = (w.bounds.width, w.bounds.height);
    assert!(effects.contains(&Effect::Limits {
        min: (320, strip),
        max: Some((width, strip)),
    }));
    assert_eq!(w.handle(at(501), Event::Deadline), [Effect::Observe]);
    let moved = PhysicalRect {
        x: 120,
        ..w.placement()
    };
    w.handle(at(800), observed(moved));
    assert_eq!(w.next_deadline(), Some(at(1200).mono));
    let larger = PhysicalRect {
        height: 80,
        ..moved
    };
    w.handle(at(801), observed(larger));
    assert!(
        w.handle(at(861), Event::Deadline)
            .contains(&Effect::Place(moved))
    );
    w.handle(at(862), observed(larger));
    assert_eq!(w.next_deadline(), Some(at(1200).mono));
    let saved = w.expanded_bounds();
    assert_eq!((saved.x, saved.height), (Some(120), 500));
    assert_eq!(
        w.handle(at(1200), Event::Deadline),
        [Effect::Persist(saved)]
    );
}
#[test]
fn steps_of_a_placement_never_move_the_window() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    let wanted = w.expanded_bounds();
    let step = PhysicalRect {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    assert!(w.handle(at(1), observed(step)).is_empty());
    assert_eq!(w.next_deadline(), Some(at(500).mono));
    assert_eq!(w.handle(at(500), Event::Deadline), [Effect::Observe]);
    assert_eq!(w.expanded_bounds(), wanted);
    let moved = PhysicalRect {
        x: 90,
        ..w.placement()
    };
    w.handle(at(501), observed(moved));
    assert_eq!(w.expanded_bounds().x, Some(90));
}
#[test]
fn a_maximized_window_with_a_panel_never_replaces_the_normal_origin() {
    for open_first in [false, true] {
        let mut w = window(Host::Windows);
        let ordinary = w.expanded_bounds();
        if open_first {
            w.handle(at(0), Event::Panel(Panel::Settings));
        }
        w.handle(
            at(1),
            Event::Observed {
                rect: monitor(0, 1.).physical,
                maximized_or_snapped: true,
            },
        );
        if !open_first {
            w.handle(at(2), Event::Panel(Panel::Settings));
        }
        w.handle(at(3), Event::Panel(Panel::None));
        assert_eq!(w.expanded_bounds(), ordinary);
        assert_ne!(w.bounds, ordinary);
    }
}
#[test]
fn linux_activation_waits_for_owner_change() {
    let mut w = window(Host::Linux);
    w.handle(at(0), Event::Show(Show::Composer));
    let generation = w.activation.as_ref().unwrap().id;
    let read = |owner| Event::Activation {
        generation,
        result: Ok(owner),
    };
    assert!(w.handle(at(100), read(Owner::Other)).is_empty());
    assert_eq!(
        w.handle(at(499), read(Owner::Overlay)),
        [Effect::FocusWebview, Effect::FocusComposer]
    );
}
#[test]
fn a_display_change_during_a_native_drag_waits_for_the_release() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    w.handle(at(0), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    let moved = PhysicalRect {
        x: 200,
        ..w.placement()
    };
    w.handle(at(10), observed(moved));
    let scaled = vec![monitor(0, 1.25), monitor(-1920, 1.5)];
    assert!(w.handle(at(20), Event::Monitors(scaled)).is_empty());
    assert_eq!(w.client(), moved);
    let effects = w.handle(at(30), Event::Gesture(Gesture::End));
    let placed = PhysicalRect {
        x: 200,
        y: moved.y,
        width: 650,
        height: 625,
    };
    assert!(effects.contains(&Effect::Place(placed)), "{effects:?}");
}
#[test]
fn unchanged_displays_keep_a_maximized_window() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    let rect = PhysicalRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };
    let maximized = Event::Observed {
        rect,
        maximized_or_snapped: true,
    };
    w.handle(at(1), maximized);
    let monitors = w.monitors.clone();
    assert!(w.handle(at(2), Event::Monitors(monitors)).is_empty());
    assert_eq!(w.client(), rect);
}
#[test]
fn bounds_return_with_their_display() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    let ordinary = Bounds {
        x: Some(-1900),
        y: Some(20),
        width: 1000,
        height: 600,
    };
    w.handle(at(0), Event::Preset(ordinary));
    let mut small = monitor(0, 1.);
    small.work.width = 800;
    let effects = w.handle(at(1), Event::Monitors(vec![small]));
    assert_eq!(w.current_bounds().width, 800);
    assert!(effects.contains(&Effect::Persist(ordinary)));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    w.handle(at(1), Event::Gesture(Gesture::End));
    assert_eq!(w.expanded_bounds(), ordinary);
    w.handle(
        at(2),
        Event::Monitors(vec![monitor(0, 1.), monitor(-1920, 1.5)]),
    );
    assert_eq!(w.current_bounds(), ordinary);
}

#[test]
fn unplugging_the_display_of_a_maximized_window_keeps_its_ordinary_origin() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    let ordinary = w.saved;
    w.handle(
        at(1),
        Event::Observed {
            rect: monitor(-1920, 1.5).physical,
            maximized_or_snapped: true,
        },
    );
    w.handle(at(2), Event::Monitors(vec![monitor(0, 1.)]));
    assert_eq!(w.current_bounds(), ordinary);
}
#[test]
fn a_start_without_the_display_keeps_its_bounds() {
    let ordinary = Bounds {
        x: Some(-1900),
        y: Some(20),
        width: 1000,
        height: 600,
    };
    let mut w = Window::new(Host::Windows, vec![monitor(0, 1.)], ordinary).unwrap();
    assert_eq!(w.current_bounds().x, Some(0));
    assert_eq!(w.expanded_bounds(), ordinary);
    let both = vec![monitor(0, 1.), monitor(-1920, 1.5)];
    w.handle(at(0), Event::Monitors(both));
    assert_eq!(w.current_bounds(), ordinary);
}
#[test]
fn a_placement_of_a_minimized_window_is_repeated_after_the_restore() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    w.handle(
        at(1),
        Event::Confirm(Status {
            visible: true,
            minimized: true,
            focused: false,
        }),
    );
    w.handle(
        at(2),
        Event::Preset(Bounds {
            width: 600,
            height: 400,
            ..w.saved
        }),
    );
    let placed = w.placement();
    assert_eq!((placed.width, placed.height), (600, 400));
    let effects = w.handle(at(3), visible(true));
    assert!(effects.contains(&Effect::Place(placed)));
}
#[test]
fn a_captured_drag_of_a_maximized_window_is_saved() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    let ordinary = w.expanded_bounds();
    let maximized = Event::Observed {
        rect: monitor(0, 1.).physical,
        maximized_or_snapped: true,
    };
    w.handle(at(1), maximized);
    w.handle(at(2), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    let click = drag(&mut w, at(3), 1., -1.);
    assert_eq!(click, []);
    drag(&mut w, at(3), 40., 30.);
    w.handle(at(4), Event::Gesture(Gesture::End));
    let moved = Bounds {
        x: Some(40),
        y: Some(30),
        ..ordinary
    };
    assert_eq!((w.bounds, w.expanded_bounds()), (moved, moved));
}
#[test]
fn a_drag_of_a_maximized_window_restores_its_size() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    let ordinary = w.expanded_bounds();
    let maximized = Event::Observed {
        rect: monitor(0, 1.).physical,
        maximized_or_snapped: true,
    };
    w.handle(at(1), maximized);
    let effects = w.handle(at(2), Event::Panel(Panel::Settings));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Place(_))));
    w.handle(at(3), Event::Panel(Panel::None));
    w.handle(at(4), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    let restored = PhysicalRect {
        x: 300,
        y: 10,
        width: 700,
        height: 700,
    };
    w.handle(at(5), observed(restored));
    w.handle(at(6), Event::Gesture(Gesture::End));
    assert_eq!(
        w.expanded_bounds(),
        Bounds {
            x: Some(300),
            y: Some(10),
            ..ordinary
        }
    );
}
#[test]
fn a_page_that_keeps_crashing_loads_again_after_the_pause() {
    let mut w = window(Host::Linux);
    let reloads = |effects: Vec<Effect>| effects.contains(&Effect::Reload);
    assert!(reloads(w.handle(at(0), Event::RendererExited)));
    assert!(!reloads(w.handle(at(1000), Event::RendererExited)));
    assert_eq!(w.next_deadline(), Some(at(5000).mono));
    assert!(reloads(w.handle(at(5000), Event::Deadline)));
    assert!(reloads(w.handle(at(20_000), Event::RendererExited)));
}
/// The page reports no size before the window is shown.
fn measured(w: &Window) -> Event {
    Event::Layout(Measurement {
        generation: w.generation,
        width: 0.,
        height: 0.,
        regions: vec![],
        context: types::InputContext::Normal,
    })
}
#[test]
fn a_page_that_does_not_answer_loads_again_until_it_does() {
    let reloads = |effects: Vec<Effect>| effects.contains(&Effect::Reload);
    let mut w = window(Host::Windows);
    w.start(at(15_000));
    assert!(!reloads(w.handle(at(34_999), Event::Deadline)));
    assert!(reloads(w.handle(at(35_000), Event::Deadline)));
    assert_eq!(w.next_deadline(), Some(at(75_000).mono));
    let late = w.handle(at(36_000), measured(&w));
    assert!(!late.contains(&Effect::Ready));
    assert!(reloads(w.handle(at(75_000), Event::Deadline)));
    w.handle(at(76_000), Event::Subscribed);
    w.handle(at(76_000), measured(&w));
    assert!(!reloads(w.handle(at(300_000), Event::Deadline)));
    assert!(w.is_unloaded());

    assert!(reloads(w.handle(at(400_000), Event::Running(true))));
    assert!(reloads(w.handle(at(420_000), Event::Deadline)));
    w.handle(at(421_000), Event::Subscribed);
    w.handle(at(421_000), measured(&w));
    assert!(!reloads(w.handle(at(900_000), Event::Deadline)));
}
#[test]
fn a_hidden_page_without_a_game_unloads_until_it_is_needed() {
    let hidden = || Event::Confirm(Status::default());
    let mut w = window(Host::Linux);
    w.handle(at(0), measured(&w));
    w.handle(at(0), Event::Running(true));
    w.handle(at(0), hidden());
    assert_eq!(w.unload, None);
    w.handle(at(1000), Event::Running(false));
    w.handle(at(30_000), hidden());
    assert_eq!(w.next_deadline(), Some(at(61_000).mono));
    let effects = w.handle(at(61_000), Event::Deadline);
    assert!(effects.contains(&Effect::Unload));
    assert!(w.is_unloaded());
    assert!(!w.handle(at(200_000), hidden()).contains(&Effect::Reload));
    let effects = w.handle(at(300_000), Event::Running(true));
    assert!(effects.contains(&Effect::Reload));
    assert!(!w.is_unloaded());

    w.handle(at(300_000), Event::Subscribed);
    w.handle(at(300_000), measured(&w));
    w.handle(at(300_000), Event::Running(false));
    w.handle(at(300_001), visible(false));
    assert_eq!(w.unload, None);
}
#[test]
fn a_late_measurement_does_not_make_an_unloaded_page_ready() {
    let mut w = window(Host::Windows);
    w.handle(at(0), measured(&w));
    w.handle(at(0), Event::Confirm(Status::default()));
    assert!(
        w.handle(at(60_000), Event::Deadline)
            .contains(&Effect::Unload)
    );
    w.handle(at(60_010), Event::Subscribed);
    let late = w.handle(at(60_015), measured(&w));
    assert!(!late.contains(&Effect::Ready));
    assert_eq!(w.next_deadline(), None);
    assert!(
        w.handle(at(300_000), Event::Running(true))
            .contains(&Effect::Reload)
    );
    w.handle(at(300_050), Event::Subscribed);
    let loaded = w.handle(at(300_100), measured(&w));
    assert!(loaded.contains(&Effect::Ready));
}
#[test]
fn a_captured_drag_follows_the_pointer_to_a_scaled_display() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(
        at(0),
        Event::Monitors(vec![monitor(0, 2.), monitor(1920, 2.)]),
    );
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Drag }));
    let start = w.placement();
    w.handle(at(2), Event::Dragged { x: 500., y: 200. });
    let mut to = |x| {
        w.handle(at(3), Event::Dragged { x, y: 200. });
        w.placement().x - start.x
    };
    assert_eq!(to(2380.), 1880);
    assert_eq!(to(2600.), 2100);
    assert_eq!(to(502.), 2);
}
#[test]
fn an_unchanged_display_report_keeps_a_resize() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    let monitors = w.monitors.clone();
    assert_eq!(w.handle(at(2), Event::Monitors(monitors)), []);
    drag(&mut w, at(3), 60., 40.);
    assert_eq!((w.bounds.width, w.bounds.height), (580, 540));
}

#[test]
fn an_unchanged_display_report_keeps_a_pending_size_request() {
    let mut w = window(Host::Windows);
    w.handle(at(0), visible(true));
    w.handle(
        at(1),
        Event::Size {
            width: 600,
            height: 540,
        },
    );
    let monitors = w.monitors.clone();
    assert_eq!(w.handle(at(2), Event::Monitors(monitors)), []);
    let target = PhysicalRect {
        width: 600,
        height: 540,
        ..w.placement()
    };
    let effects = w.handle(at(3), observed(target));
    assert!(effects.contains(&Effect::SizeResult(Some(w.saved))));
    assert_eq!((w.saved.width, w.saved.height), (600, 540));
}
#[test]
fn an_exit_of_the_page_ends_and_saves_a_resize() {
    let mut w = window(Host::Linux);
    w.handle(at(0), Event::Running(true));
    w.handle(at(0), visible(true));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    drag(&mut w, at(2), 60., 40.);
    let effects = w.handle(at(3), Event::RendererExited);
    assert!(effects.iter().any(|e| matches!(e, Effect::Probe(_))));
    assert_eq!((w.saved.width, w.saved.height), (580, 540));
    let effects = w.handle(at(403), Event::Deadline);
    assert!(effects.contains(&Effect::Persist(w.bounds)));
}
#[test]
fn a_strip_near_the_bottom_expands_inside_the_work_area() {
    for forced in [false, true] {
        let mut w = window(Host::Linux);
        w.handle(at(0), visible(true));
        w.handle(at(0), Event::Collapse(40));
        w.handle(at(1), Event::Settled(w.collapse));
        let moved = PhysicalRect {
            y: 1030,
            ..w.placement()
        };
        w.handle(at(800), observed(moved));
        w.handle(at(900), if forced { Event::Wake } else { Event::Expand });
        assert_eq!((w.bounds.y, w.bounds.height), (Some(580), 500));
    }
}
#[test]
fn a_size_that_the_desktop_refused_is_read_after_a_held_resize() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    drag(&mut w, at(2), 60., 40.);
    let refused = PhysicalRect {
        width: 550,
        ..w.placement()
    };
    assert_eq!(w.handle(at(502), Event::Deadline), [Effect::Observe]);
    w.handle(at(502), observed(refused));
    w.handle(at(900), Event::Gesture(Gesture::End));
    let effects = w.handle(at(1400), Event::Deadline);
    assert!(effects.contains(&Effect::Observe));
    w.handle(at(1400), observed(refused));
    assert_eq!(w.saved.width, 550);
}

#[test]
fn a_held_resize_back_to_its_start_still_reads_the_desktop_bounds() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    drag(&mut w, at(2), 60., 40.);
    drag(&mut w, at(3), 0., 0.);
    assert_eq!(w.bounds, w.saved);
    assert_eq!(w.handle(at(503), Event::Deadline), [Effect::Observe]);
    w.handle(at(900), Event::Gesture(Gesture::End));
    assert_eq!(w.handle(at(1400), Event::Deadline), [Effect::Observe]);
}

#[test]
fn shutdown_keeps_a_resize_that_the_user_has_not_released() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(at(1), Event::Panel(Panel::Settings));
    w.handle(at(2), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    drag(&mut w, at(3), 60., 40.);
    w.handle(at(4), Event::Shutdown);
    let saved = w.expanded_bounds();
    assert_eq!((saved.width, saved.height), (580, 540));
    assert_eq!(w.next_deadline(), None);
}

#[test]
fn shutdown_leaves_the_pending_size_reply_for_the_app_to_close() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(
        at(1),
        Event::Size {
            width: 600,
            height: 540,
        },
    );
    assert!(w.handle(at(2), Event::Shutdown).is_empty());
    assert!(w.size.is_none());
}

#[test]
fn hiding_finishes_a_resize_before_a_queued_pointer_move() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(at(1), Event::Gesture(Gesture::Begin { edge: Edge::Se }));
    drag(&mut w, at(2), 60., 40.);
    w.handle(at(3), Event::Hide { explicit: true });
    assert!(
        w.handle(at(4), Event::Dragged { x: 120., y: 80. })
            .is_empty()
    );
    assert_eq!((w.saved.width, w.saved.height), (580, 540));
}

#[test]
fn expansion_saves_the_position_after_the_strips_move_was_already_saved() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(true));
    w.handle(at(0), Event::Collapse(40));
    w.handle(at(1), Event::Settled(w.collapse));
    w.handle(at(501), Event::Deadline);
    w.handle(
        at(800),
        observed(PhysicalRect {
            y: 1030,
            ..w.placement()
        }),
    );
    assert!(
        w.handle(at(1200), Event::Deadline)
            .contains(&Effect::Persist(w.saved))
    );
    w.handle(at(1300), Event::Wake);
    assert_eq!(w.saved.y, Some(580));
    assert!(
        w.handle(at(1700), Event::Deadline)
            .contains(&Effect::Persist(w.saved))
    );
}

#[test]
fn hiding_or_minimizing_cancels_a_pending_size_request() {
    for status in [
        Status {
            visible: false,
            focused: false,
            minimized: false,
        },
        Status {
            visible: true,
            focused: false,
            minimized: true,
        },
    ] {
        let mut w = window(Host::Linux);
        w.handle(at(0), visible(true));
        w.handle(
            at(1),
            Event::Size {
                width: 600,
                height: 540,
            },
        );
        let effects = w.handle(at(10), Event::Confirm(status));
        assert!(effects.contains(&Effect::SizeResult(None)));
        assert!(w.handle(at(260), Event::Deadline).is_empty());
    }
}
