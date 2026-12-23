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
        let mut w = window(Host::Linux);
        w.handle(at(0), visible(true));
        w.handle(at(0), Event::Gesture(Gesture::Begin { edge }));
        w.handle(at(1), Event::Gesture(Gesture::Move { dx, dy }));
        w.handle(at(2), Event::Gesture(Gesture::End));
        assert_eq!(w.saved, w.bounds);
        let b = w.bounds;
        (b.x.unwrap(), b.y.unwrap(), b.width, b.height)
    };
    assert_eq!(resize(Edge::Se, 60., 40.), (60, 60, 580, 540));
    assert_eq!(resize(Edge::Nw, -30., -20.), (30, 40, 550, 520));
    assert_eq!(resize(Edge::W, 900., 50.), (260, 60, 320, 500));
    assert_eq!(resize(Edge::N, 50., 900.), (60, 280, 520, 280));
}
#[test]
fn collapsed_move_keeps_origin_and_native_minimum_does_not_loop() {
    let mut w = window(Host::Linux);
    w.handle(at(0), visible(false));
    w.handle(at(0), Event::Collapse(1));
    w.handle(at(1), Event::Settled(w.collapse));
    let effects = w.handle(at(241), Event::Deadline);
    let (width, strip) = (w.bounds.width, w.bounds.height);
    assert!(effects.contains(&Effect::Limits {
        min: (320, strip),
        max: Some((width, strip)),
    }));
    assert_eq!(w.handle(at(741), Event::Deadline), [Effect::Observe]);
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
fn temporary_modal_placement_never_replaces_normal_origin() {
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
        assert_eq!(w.bounds, ordinary);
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
