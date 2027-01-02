use std::{collections::HashSet, error::Error, sync::Arc, time::Instant};

use tauri::{
    AppHandle, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
    async_runtime, webview::NewWindowResponse,
};
use tokio::sync::watch;

use super::{
    APP, App, Clock, Event, Poster, Waiting,
    integration::{self, Integration},
    keys,
    native::{self, Desktop, HOST, Session, Surface},
    post,
    profile::Profile,
    run_timer,
    samplers::Samplers,
};
use crate::{
    account, config,
    desktop::tray,
    diagnostics,
    ids::Id,
    ipc::{self, types::Build},
    lifecycle::{self, Lifecycle, Shortcuts},
    platform::GameSample,
    release, settings,
    window::Window,
};

pub fn run() {
    if let Err(error) = start() {
        fail(error.as_ref());
    }
}

fn fail(error: &dyn Error) -> ! {
    native::show_failure(error.to_string());
    std::process::exit(1);
}

fn start() -> Result<(), Box<dyn Error>> {
    let session =
        native::select_session().map_err(|_| "An X11 or XWayland display is required.")?;
    tauri::webview_version().map_err(|_| native::MISSING_WEBVIEW)?;
    let mut context = tauri::generate_context!();
    let portable = config::PORTABLE.then(|| {
        let identifier = &mut context.config_mut().identifier;
        let legacy_identifier = identifier.clone();
        identifier.push_str(".portable");
        legacy_identifier
    });
    native::replace_other_build(&context.config().identifier);
    tauri::Builder::default()
        .plugin(tray::single_instance(integration::dispatch()))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(ipc::commands::handle)
        .on_window_event(|_, event| forward(event))
        .setup(move |app| {
            // Tauri panics on an error of this hook.
            if let Err(error) = install(app.handle(), session, portable.as_deref()) {
                fail(error.as_ref());
            }
            post(Event::Started);
            Ok(())
        })
        .build(context)?
        .run(|_, event| match event {
            RunEvent::ExitRequested {
                code: None, api, ..
            } => {
                api.prevent_exit();
                post(Event::Lifecycle(lifecycle::Event::Quit));
            }
            RunEvent::Exit => post(Event::Exiting),
            _ => {}
        });
    Ok(())
}

fn forward(event: &WindowEvent) {
    tray::close_requested(event, &integration::dispatch());
    match event {
        WindowEvent::Focused(_) => post(native::Event::Status.into()),
        WindowEvent::Moved(_) => post(native::Event::Moved.into()),
        WindowEvent::Resized(_) => {
            post(native::Event::Status.into());
            post(native::Event::Moved.into());
        }
        WindowEvent::ScaleFactorChanged { .. } => post(native::Event::Displays.into()),
        _ => {}
    }
}

fn install(
    app: &AppHandle,
    session: Session,
    portable: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let profile = match portable {
        Some(legacy_identifier) => Profile::portable(app.path(), legacy_identifier)
            .map_err(|_| "The portable settings could not be opened or imported. Check the profile folder. If updating, run the new EXE beside the TCOData folder you want to import.")?,
        None => {
            Profile::installed(app.path()).map_err(|_| "The settings folder is not available.")?
        }
    };
    let clock = Clock(Instant::now());
    let settings = settings::load(profile.root(), clock.now().unix_ms);
    let saved = settings.settings();
    let version = app.package_info().version.to_string();
    diagnostics::install(profile.logs(), version, saved.desktop.debug_logging)
        .map_err(|_| "The log is not available.")?;
    log::info!("started");
    log::info!(commit = config::COMMIT; "build");

    let poster = Poster(app.clone());
    let unusable = |_| "The overlay window is not available.";
    let surface = Surface::new(open_window(app, &profile)?, session, &poster).map_err(unusable)?;
    // The clean-up after a crash comes before the detection starts.
    let desktop = Desktop::new(session, &surface, profile.panel_record(), &poster);
    let window = Window::new(HOST, surface.monitors(), saved.window.bounds)
        .ok_or("No monitor is available.")?;
    let account = account::Account::new(&saved.setup, config::SIGN_IN_URL);
    let shortcuts = saved.shortcuts.clone();
    let (timer, deadline) = watch::channel(None);
    async_runtime::spawn(run_timer(clock, deadline, poster.clone()));
    if cfg!(feature = "prod") {
        async_runtime::spawn(watch_releases(poster.clone()));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(program) = crate::desktop::autostart::program(app) {
            native::watch_program(program);
        }
        let poster = poster.clone();
        async_runtime::spawn(async move {
            match native::terminated().await {
                Ok(()) => poster.post(Event::Lifecycle(lifecycle::Event::Quit)),
                Err(_) => log::warn!("termination signals not watched"),
            }
        });
    }

    let state = App {
        handle: app.clone(),
        clock,
        profile: Arc::new(profile),
        build: build(app),
        account_generation: account.generation(),
        serial: Id(0),
        host_session: session,
        account,
        credential_save: Default::default(),
        session: Default::default(),
        chat: crate::chat::Chat::default(),
        settings,
        lifecycle: Lifecycle::new(HOST),
        window,
        bridge: Default::default(),
        shortcuts: keys::manager(shortcuts.clone()),
        stream: Default::default(),
        link: Default::default(),
        surface,
        desktop: Some(desktop),
        presentation: Default::default(),
        integration: Integration::install(app),
        shortcut_adapter: keys::adapter(app.clone()),
        shortcut_scope: Shortcuts::Off,
        shared_shortcuts: shortcuts,
        reported_keys: HashSet::new(),
        taken_keys: Vec::new(),
        sign_in: Default::default(),
        chat_settings: None,
        bridge_shared: Default::default(),
        bridge_logged: None,
        game: GameSample::default(),
        samplers: Samplers::default(),
        waiting: Waiting::default(),
        timer,
        closing: None,
        poster,
    };
    APP.set(Some(state));
    Ok(())
}

async fn watch_releases(poster: Poster) {
    loop {
        if let Some(version) = release::update().await {
            poster.post(Event::Update(version));
        }
        tokio::time::sleep(release::INTERVAL).await;
    }
}

fn build(app: &AppHandle) -> Build {
    Build {
        version: app.package_info().version.to_string(),
        channel: config::CHANNEL.into(),
        platform: std::env::consts::OS.into(),
        portable: config::PORTABLE,
        profiling: cfg!(feature = "perf-probes"),
        update: None,
    }
}

fn open_window(app: &AppHandle, profile: &Profile) -> Result<WebviewWindow, Box<dyn Error>> {
    let config = app.config().app.windows.first().ok_or("No window.")?;
    let mut builder = WebviewWindowBuilder::<Wry, _>::from_config(app, config)?
        .title(&app.package_info().name)
        .on_navigation(is_own_page)
        .on_download(|_, _| false)
        .on_new_window(|_, _| NewWindowResponse::Deny);
    if let Some(folder) = profile.webview() {
        builder = builder.data_directory(folder.to_owned());
    }
    #[cfg(windows)]
    {
        builder = builder.no_redirection_bitmap(true);
    }
    Ok(builder.build()?)
}

/// The page and its isolation frame. Links open in the browser through a command.
fn is_own_page(url: &tauri::Url) -> bool {
    let is_isolation = |name: &str| name.starts_with("isolation-");
    match (url.scheme(), url.host_str()) {
        ("about", _) => url.path() == "blank" || url.path() == "srcdoc",
        ("tauri", Some("localhost")) => true,
        ("http", Some(host)) => {
            let is_own =
                host == "tauri.localhost" || is_isolation(host) && host.ends_with(".localhost");
            cfg!(windows) && url.port().is_none() && is_own
        }
        (scheme, Some("localhost")) => is_isolation(scheme),
        _ => false,
    }
}

impl App {
    pub(super) fn start(&mut self) {
        let effects = self.window.start(self.now());
        self.present(effects);
        self.identify_chat();
        self.start_account();
        // Without the saved choice the login entry stays as it is.
        if !self.settings.is_blocked() {
            self.apply_login(self.settings.settings().desktop.auto_launch);
        }
        self.samplers = Samplers::start(self.host_session, &self.poster);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_stays_on_its_own_pages() {
        let own = |address: &str| is_own_page(&tauri::Url::parse(address).unwrap());
        assert!(own("tauri://localhost/index.html"));
        assert!(own("isolation-0a1b://localhost"));
        assert_eq!(own("http://isolation-0a1b.localhost/"), cfg!(windows));
        assert_eq!(own("http://tauri.localhost/"), cfg!(windows));
        for address in [
            "https://example.org/",
            "https://isolation-0a1b.localhost.example.org/",
            "https://tauri.localhost/",
            "http://tauri.localhost:8080/",
            "http://isolation-0a1b.localhost:8080/",
            "tauri://example.org/",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "data:text/html,x",
        ] {
            assert!(!own(address), "{address}");
        }
    }
}
