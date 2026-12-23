use std::{
    rc::{Rc, Weak},
    sync::mpsc,
    time::{Duration, Instant},
};

use tauri::webview::PlatformWebview;
use webview2_com::{
    ContextMenuRequestedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR, COREWEBVIEW2_PROCESS_FAILED_KIND,
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, ICoreWebView2, ICoreWebView2_11,
        ICoreWebView2ContextMenuRequestedEventArgs, ICoreWebView2Environment9,
    },
    NavigationCompletedEventHandler, ProcessFailedEventHandler, take_pwstr,
};
use windows::{
    Win32::System::Com::IStream,
    core::{BOOL, Interface, PWSTR, Result, w},
};

use super::{
    native,
    overlay::{OverlayEvent, State, gone},
};
use crate::platform::WindowError;

const RELOAD_PAUSE: Duration = Duration::from_secs(5);

struct MainThread(Weak<State>);

// SAFETY: `WindowsOverlay::attach` checks that it runs on the thread of the window, where Tauri
// then runs or drops the closure in place.
unsafe impl Send for MainThread {}

impl MainThread {
    fn into_inner(self) -> Weak<State> {
        self.0
    }
}

pub(super) fn attach(state: &Rc<State>) -> std::result::Result<(), WindowError> {
    let (sender, receiver) = mpsc::channel();
    let weak = MainThread(Rc::downgrade(state));
    state
        .window
        .with_webview(move |webview| {
            let _ = sender.send(configure(&webview, &weak.into_inner()).map_err(native));
        })
        .map_err(gone)?;
    receiver.try_recv().unwrap_or(Err(WindowError::NotFound))
}

fn configure(platform: &PlatformWebview, state: &Weak<State>) -> Result<()> {
    let environment = platform.environment();
    let mut version = PWSTR::null();
    // SAFETY: `version` is writable and `take_pwstr` frees the returned string.
    let version = unsafe {
        environment.BrowserVersionString(&mut version)?;
        take_pwstr(version)
    };
    log::info!(runtime = version.as_str(); "webview2");
    // SAFETY: The controller is valid on its own thread.
    let webview = unsafe { platform.controller().CoreWebView2() }?;
    recover(&webview, state)?;
    limit_menus(&webview, environment.cast()?)
}

fn recover(webview: &ICoreWebView2, state: &Weak<State>) -> Result<()> {
    let mut token = 0;
    let weak = Weak::clone(state);
    let failed = ProcessFailedEventHandler::create(Box::new(move |webview, args| {
        let (Some(state), Some(webview), Some(args)) = (weak.upgrade(), webview, args) else {
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        // SAFETY: `kind` is writable for the call.
        unsafe { args.ProcessFailedKind(&mut kind) }?;
        log::error!(kind = kind.0; "webview2 process failed");
        process_failed(&state, &webview, kind);
        Ok(())
    }));
    let weak = Weak::clone(state);
    let loaded = NavigationCompletedEventHandler::create(Box::new(move |_, _| {
        if let Some(state) = weak.upgrade() {
            state.schedule_raise();
        }
        Ok(())
    }));
    // SAFETY: `token` is writable and the webview keeps its own reference to each handler.
    unsafe {
        webview.add_ProcessFailed(&failed, &mut token)?;
        webview.add_NavigationCompleted(&loaded, &mut token)
    }
}

fn process_failed(state: &State, webview: &ICoreWebView2, kind: COREWEBVIEW2_PROCESS_FAILED_KIND) {
    match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => state.schedule_raise(),
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
            state.emit(OverlayEvent::BrowserExited);
        }
        // Without its frame process the isolation frame drops every command.
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
        | COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => {
            let now = Instant::now();
            // SAFETY: The webview is valid while it calls this handler.
            let reloading =
                may_reload(state.last_reload.get(), now) && unsafe { webview.Reload() }.is_ok();
            if reloading {
                state.last_reload.set(Some(now));
            }
            state.emit(OverlayEvent::RendererExited { reloading });
        }
        _ => {}
    }
}

fn may_reload(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= RELOAD_PAUSE)
}

fn limit_menus(webview: &ICoreWebView2, environment: ICoreWebView2Environment9) -> Result<()> {
    let requested = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        match limit_menu(&args, &environment) {
            Ok(true) => Ok(()),
            // SAFETY: The arguments are valid during the event. This suppresses the menu.
            Ok(false) | Err(_) => unsafe { args.SetHandled(true) },
        }
    }));
    let mut token = 0;
    // SAFETY: `token` is writable and the webview keeps its own reference to the handler.
    unsafe {
        webview
            .cast::<ICoreWebView2_11>()?
            .add_ContextMenuRequested(&requested, &mut token)
    }
}

/// Returns whether the menu may open.
fn limit_menu(
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
    environment: &ICoreWebView2Environment9,
) -> Result<bool> {
    let mut editable = BOOL::default();
    let mut count = 0;
    // SAFETY: The arguments are valid during the event and each output is writable.
    let items = unsafe {
        args.ContextMenuTarget()?.IsEditable(&mut editable)?;
        let items = args.MenuItems()?;
        items.Count(&mut count)?;
        items
    };
    if !editable.as_bool() {
        return Ok(false);
    }
    let mut following = None;
    for index in (0..count).rev() {
        let mut name = PWSTR::null();
        // SAFETY: `index` is in range and `take_pwstr` frees the returned name.
        let name = unsafe {
            items.GetValueAtIndex(index)?.Name(&mut name)?;
            take_pwstr(name)
        };
        let Some(group) = command_group(&name) else {
            // SAFETY: `index` is in range.
            unsafe { items.RemoveValueAtIndex(index) }?;
            continue;
        };
        if following.is_some_and(|following| following != group) {
            // SAFETY: `index + 1` is the position of an existing item.
            unsafe {
                let separator = environment.CreateContextMenuItem(
                    w!(""),
                    None::<&IStream>,
                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
                )?;
                items.InsertValueAtIndex(index + 1, &separator)?;
            }
        }
        following = Some(group);
    }
    Ok(following.is_some())
}

/// WebView2 names are not localized, only labels are.
fn command_group(name: &str) -> Option<u8> {
    match name {
        "undo" | "redo" => Some(0),
        "cut" | "copy" | "paste" => Some(1),
        "selectAll" => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_crash_within_five_seconds_does_not_reload() {
        let first = Instant::now();
        assert!(may_reload(None, first));
        assert!(!may_reload(
            Some(first),
            first + Duration::from_millis(4999)
        ));
        assert!(may_reload(Some(first), first + RELOAD_PAUSE));
    }
}
