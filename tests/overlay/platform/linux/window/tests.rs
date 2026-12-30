use std::process::{Child, Command, Stdio};
use std::time::Instant;

use super::*;

const LIMIT: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_millis(400);

struct WindowManager(Child);

impl WindowManager {
    fn start() -> Self {
        let child = Command::new("openbox")
            .args(["--sm-disable", "--config-file", "/dev/null"])
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }
}

impl Drop for WindowManager {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run_events(time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        while gtk::events_pending() {
            gtk::main_iteration();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let end = Instant::now() + LIMIT;
    while !condition() {
        assert!(Instant::now() < end, "timed out: {what}");
        run_events(Duration::from_millis(20));
    }
}

fn new_window(x: i32, width: i32) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .decorated(false)
        .default_width(width)
        .default_height(200)
        .build();
    window.move_(x, 100);
    window
}

fn new_game() -> gtk::ApplicationWindow {
    let game = new_window(500, 300);
    game.connect_realize(|game| change_class(game, "steam_app_1151340"));
    game
}

fn change_class(window: &gtk::ApplicationWindow, class: &str) {
    gdk::property_change(
        &window.window().unwrap(),
        &gdk::Atom::intern("WM_CLASS"),
        &gdk::Atom::intern("STRING"),
        8,
        gdk::PropMode::Replace,
        gdk::ChangeData::UChars(format!("{class}\0{class}\0").as_bytes()),
    );
}

fn takes_input_at(window: &gtk::ApplicationWindow, x: i32, y: i32) -> bool {
    let pointer = window.display().default_seat().unwrap().pointer().unwrap();
    pointer.warp(&GtkWindowExt::screen(window).unwrap(), x, y);
    window.display().sync();
    pointer
        .window_at_position()
        .0
        .is_some_and(|hit| Some(hit.toplevel()) == window.window())
}

fn property(window: &X11Window, name: &str) -> String {
    let xid = window.x11_window().unwrap().xid().to_string();
    window.window.display().sync();
    let output = Command::new("xprop")
        .args(["-id", &xid, name])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn regions_round_outward() {
    let rect = PhysicalRect {
        x: 3,
        y: -3,
        width: 4,
        height: 2,
    };
    assert_eq!(logical(&rect, 2), RectangleInt::new(1, -2, 3, 2));
}

/// Run it only on a private display:
/// `env -u WAYLAND_DISPLAY GDK_BACKEND=x11 xvfb-run -a cargo test window_contract -- --ignored`
#[test]
#[ignore = "needs Xvfb, openbox and xprop"]
fn follows_the_window_contract_on_x11() {
    assert!(
        std::env::var_os("WAYLAND_DISPLAY").is_none(),
        "use a private display"
    );
    let _manager = WindowManager::start();
    gtk::init().unwrap();
    run_events(SETTLE);
    let game = new_game();
    game.show_all();
    let session = Session {
        desktop: Desktop::X11,
        wayland: false,
        plasma: false,
    };
    let gtk_window = new_window(100, 200);
    let overlay = X11Window::new(gtk_window.clone(), session).unwrap();
    assert!(
        property(&overlay, "WM_CLASS").contains("\"text-chat-overlay\", \"text-chat-overlay\"")
    );
    let owner = |expected| wait_for("foreground", || overlay.foreground() == Ok(expected));
    wait_for("the game window", || overlay.game_rect().is_ok());
    overlay.activate(Target::Game).unwrap();
    owner(Owner::Game);
    assert_eq!(overlay.game_rect().unwrap().x, 500);
    assert_eq!(overlay.mapping(), None);
    for class in ["", "(null)"] {
        change_class(&game, class);
        assert_eq!(overlay.foreground(), Ok(Owner::Unidentified));
    }
    change_class(&game, "steam_app_1151340");

    overlay.set_topmost(true).unwrap();
    overlay.show_passive().unwrap();
    run_events(SETTLE);
    assert_eq!(overlay.foreground(), Ok(Owner::Game));
    assert_eq!(overlay.mapping(), Some(1));
    assert!(property(&overlay, "_NET_WM_STATE").contains("_NET_WM_STATE_ABOVE"));

    overlay.apply(InputSurface::Empty).unwrap();
    assert!(!takes_input_at(&gtk_window, 150, 150));
    let region = PhysicalRect {
        x: 0,
        y: 0,
        width: 60,
        height: 60,
    };
    overlay.apply(InputSurface::Regions(vec![region])).unwrap();
    gtk_window.resize(250, 220);
    run_events(SETTLE);
    assert!(takes_input_at(&gtk_window, 120, 120));
    assert!(!takes_input_at(&gtk_window, 200, 200));

    gtk_window.move_(140, 130);
    run_events(SETTLE);
    overlay.hide().unwrap();
    run_events(SETTLE);
    assert_eq!(overlay.mapping(), None);
    overlay.show_passive().unwrap();
    run_events(SETTLE);
    assert_eq!(overlay.foreground(), Ok(Owner::Game));
    assert_eq!(overlay.mapping(), Some(2));
    assert_eq!(gtk_window.position(), (140, 130));
    assert!(!takes_input_at(&gtk_window, 250, 250));
    overlay.apply(InputSurface::Whole).unwrap();
    assert!(takes_input_at(&gtk_window, 250, 250));

    overlay.restore().unwrap();
    assert_eq!(overlay.mapping(), Some(2));
    overlay.minimize().unwrap();
    run_events(SETTLE);
    overlay.restore().unwrap();
    overlay.show_passive().unwrap();
    overlay.set_topmost(true).unwrap();
    run_events(SETTLE);
    assert_eq!(overlay.foreground(), Ok(Owner::Game));
    assert_eq!(overlay.mapping(), Some(3));
    assert_eq!(overlay.live_mapping().get(), overlay.mapping());
    assert!(!is_minimized(&gtk_window));
    assert_eq!(gtk_window.position(), (140, 130));
    assert!(takes_input_at(&gtk_window, 250, 250));

    let start = Instant::now();
    for _ in 0..50 {
        overlay.hide().unwrap();
        overlay.show_passive().unwrap();
    }
    assert!(
        start.elapsed() < LIMIT,
        "the window manager was not noticed"
    );
    overlay.set_topmost(true).unwrap();
    run_events(SETTLE);
    assert!(property(&overlay, "_NET_WM_STATE").contains("_NET_WM_STATE_ABOVE"));
    overlay.activate(Target::Overlay).unwrap();
    owner(Owner::Overlay);
    overlay.show_passive().unwrap();
    overlay.set_topmost(true).unwrap();
    run_events(SETTLE);
    assert_eq!(overlay.foreground(), Ok(Owner::Overlay));
    assert_eq!(overlay.has_input_focus(), Ok(true));
    overlay.activate(Target::Game).unwrap();
    owner(Owner::Game);

    overlay.set_focusable(false).unwrap();
    run_events(SETTLE);
    let hints = property(&overlay, "WM_HINTS");
    assert!(
        hints.contains("Client accepts input or input focus: False"),
        "{hints}"
    );
    let overlay_window = overlay.x11_window().unwrap();
    overlay
        .x11
        .request_activation(overlay_window.xid(), &overlay_window)
        .unwrap();
    run_events(SETTLE);
    assert_eq!(overlay.foreground(), Ok(Owner::Game));
    overlay.activate(Target::Overlay).unwrap();
    owner(Owner::Overlay);
}
