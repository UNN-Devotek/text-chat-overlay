use std::cell::Cell;
use std::ptr;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::gdk::{EventMask, RGBA};
use gtk::gio;
use gtk::glib::{self, gobject_ffi, subclass::SignalId, translate::IntoGlib};
use gtk::prelude::*;
use webkit2gtk::{
    ContextMenu, ContextMenuAction, ContextMenuExt, ContextMenuItem, ContextMenuItemExt,
    HitTestResultExt, WebView, WebViewExt,
};

const RELOAD_PAUSE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererExit {
    /// The page loads again. Reset temporary window constraints and gestures.
    Reloading,
    /// The process ended again within the pause. The page stays empty.
    Stopped,
}

/// Call on the GTK thread inside `with_webview`. `on_exit` runs when the render process ends.
pub fn configure(
    webview: &WebView,
    composited: bool,
    wayland: bool,
    on_exit: impl Fn(RendererExit) + 'static,
) {
    let alpha = if composited { 0.0 } else { 1.0 };
    webview.set_background_color(&RGBA::new(0.0, 0.0, 0.0, alpha));
    if wayland {
        use_discrete_scrolling(webview);
    }
    if let Some(settings) = WebViewExt::settings(webview) {
        webkit2gtk::SettingsExt::set_enable_write_console_messages_to_stdout(&settings, true);
    }
    leave_edges_to_the_page(webview);
    install_editing_menu(webview);
    recover_renderer(webview, on_exit);
}

/// Tauri starts a native resize in the outer 5 px of the window and hides those events from the
/// page. KWin ends such a resize after its first step, so the page has its own resize handles.
/// The same signals carry the back and forward buttons of Wry, which the page does not use.
fn leave_edges_to_the_page(webview: &WebView) {
    for name in [
        "button-press-event",
        "button-release-event",
        "motion-notify-event",
        "touch-event",
    ] {
        let Some(signal) = SignalId::lookup(name, webview.type_()) else {
            continue;
        };
        // SAFETY: The instance is alive, and with this mask GLib reads only the signal number.
        unsafe {
            gobject_ffi::g_signal_handlers_disconnect_matched(
                webview.as_ptr().cast(),
                gobject_ffi::G_SIGNAL_MATCH_ID,
                signal.into_glib(),
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
        }
    }
}

/// The first smooth scroll step can read zero under XWayland.
fn use_discrete_scrolling(webview: &WebView) {
    let apply = |webview: &WebView| {
        if let Some(window) = webview.window() {
            let events = window.events() | EventMask::SCROLL_MASK;
            window.set_events(events & !EventMask::SMOOTH_SCROLL_MASK);
        }
    };
    apply(webview);
    webview.connect_realize(apply);
}

fn recover_renderer(webview: &WebView, on_exit: impl Fn(RendererExit) + 'static) {
    let last_reload = Cell::new(None);
    webview.connect_web_process_terminated(move |webview, _| {
        let now = Instant::now();
        if may_reload(last_reload.get(), now) {
            last_reload.set(Some(now));
            on_exit(RendererExit::Reloading);
            webview.reload();
        } else {
            on_exit(RendererExit::Stopped);
        }
    });
}

fn may_reload(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= RELOAD_PAUSE)
}

fn install_editing_menu(webview: &WebView) {
    let history: Rc<[ContextMenuItem]> = ["Undo", "Redo"]
        .map(|name| history_item(webview, name))
        .into();
    webview.connect_context_menu(move |_, menu, _, target| {
        filter_menu(menu, target.context_is_editable(), &history);
        // True suppresses the menu.
        menu.n_items() == 0
    });
}

/// WebKitGTK has no stock items for the edit history.
fn history_item(webview: &WebView, command: &'static str) -> ContextMenuItem {
    let action = gio::SimpleAction::new(command, None);
    let webview = glib::object::ObjectExt::downgrade(webview);
    action.connect_activate(move |_, _| {
        if let Some(webview) = webview.upgrade() {
            webview.execute_editing_command(command);
        }
    });
    ContextMenuItem::from_gaction(&action, command, None)
}

/// Keeps the enabled state that WebKitGTK gave its own items.
fn filter_menu(menu: &ContextMenu, editable: bool, history: &[ContextMenuItem]) {
    let stock = menu.items();
    menu.remove_all();
    let groups: [&[ContextMenuAction]; 2] = [
        &[
            ContextMenuAction::Cut,
            ContextMenuAction::Copy,
            ContextMenuAction::Paste,
        ],
        &[ContextMenuAction::SelectAll],
    ];
    if editable {
        history.iter().for_each(|item| menu.append(item));
    }
    for actions in groups {
        let items: Vec<_> = actions
            .iter()
            .filter_map(|action| stock.iter().find(|item| item.stock_action() == *action))
            .collect();
        if !items.is_empty() && menu.n_items() > 0 {
            menu.append(&ContextMenuItem::new_separator());
        }
        items.into_iter().for_each(|item| menu.append(item));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn reloads_once_within_the_pause() {
        let start = Instant::now();
        assert!(may_reload(None, start));
        assert!(!may_reload(
            Some(start),
            start + Duration::from_millis(4_999)
        ));
        assert!(may_reload(Some(start), start + RELOAD_PAUSE));
    }

    fn run_until(what: &str, condition: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !condition() {
            assert!(Instant::now() < end, "timed out: {what}");
            while gtk::events_pending() {
                gtk::main_iteration();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn open_menu(webview: &WebView, menus: &Rc<RefCell<Vec<Vec<String>>>>) -> Vec<String> {
        let page = "<style>*{margin:0;border:0}textarea{width:200px;height:100px}</style>\
                    <textarea autofocus>text</textarea><p>text";
        menus.borrow_mut().clear();
        webview.load_html(page, None);
        run_until("the page", || !webview.is_loading());
        run_until("a menu", || {
            let _ = std::process::Command::new("xdotool")
                .args(["key", "Escape", "click", "3"])
                .status();
            !menus.borrow().is_empty()
        });
        menus.borrow_mut().remove(0)
    }

    /// Run it only on a private display:
    /// `env -u WAYLAND_DISPLAY GDK_BACKEND=x11 xvfb-run -a cargo test webview_contract -- --ignored`
    #[test]
    #[ignore = "needs Xvfb and xdotool"]
    fn follows_the_webview_contract() {
        assert!(
            std::env::var_os("WAYLAND_DISPLAY").is_none(),
            "use a private display"
        );
        gtk::init().unwrap();
        let window = gtk::Window::new(gtk::WindowType::Popup);
        window.set_default_size(400, 300);
        let webview = WebView::new();
        let exits = Rc::new(RefCell::new(Vec::new()));
        let seen = exits.clone();
        configure(&webview, true, true, move |exit| {
            seen.borrow_mut().push(exit);
        });
        let menus = Rc::new(RefCell::new(Vec::new()));
        let shown = menus.clone();
        webview.connect_context_menu(move |_, menu, _, _| {
            let items = menu.items();
            let names = items.iter().map(|item| match item.gaction() {
                _ if item.is_separator() => "-".to_owned(),
                Some(action) if item.stock_action() == ContextMenuAction::Custom => {
                    action.name().to_string()
                }
                _ => format!("{:?}", item.stock_action()),
            });
            shown.borrow_mut().push(names.collect::<Vec<_>>());
            true
        });
        window.add(&webview);
        window.show_all();

        let pointer = window.display().default_seat().unwrap().pointer().unwrap();
        let screen = GtkWindowExt::screen(&window).unwrap();
        pointer.warp(&screen, 100, 50);
        let editing = [
            "Undo",
            "Redo",
            "-",
            "Cut",
            "Copy",
            "Paste",
            "-",
            "SelectAll",
        ];
        assert_eq!(open_menu(&webview, &menus), editing);

        for expected in [RendererExit::Reloading, RendererExit::Stopped] {
            webview.terminate_web_process();
            run_until("the exit", || exits.borrow().last() == Some(&expected));
            run_until("the page", || !webview.is_loading());
        }
        assert_eq!(exits.borrow().len(), 2);
    }
}
