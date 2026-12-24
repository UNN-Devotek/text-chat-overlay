fn main() {
    check_dev_url("TCO_DEV_RELAY_URL", "wss://", false);
    check_dev_url("TCO_DEV_SIGN_IN_URL", "https://", true);
    bridge_archive();
    #[cfg(feature = "desktop")]
    desktop();
}

/// An empty copy tells the overlay that this build carries no mod.
fn bridge_archive() {
    const NAME: &str = "TCO_BRIDGE_ARCHIVE";
    println!("cargo:rerun-if-env-changed={NAME}");
    let source = std::env::var(NAME).unwrap_or_default();
    let archive = match source.is_empty() {
        true => Vec::new(),
        false => {
            println!("cargo:rerun-if-changed={source}");
            std::fs::read(&source).unwrap_or_else(|error| panic!("{NAME}: {error}"))
        }
    };
    let folder = std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR");
    std::fs::write(format!("{folder}/bridge.ba2"), archive).expect("OUT_DIR is writable");
}

fn check_dev_url(name: &str, scheme: &str, path_allowed: bool) {
    println!("cargo:rerun-if-env-changed={name}");
    let url = std::env::var(name).unwrap_or_default();
    if url.is_empty() {
        return;
    }
    // The value stays out of the message because CI logs are public.
    let rest = url
        .strip_prefix(scheme)
        .unwrap_or_else(|| panic!("{name} must start with {scheme}"));
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = authority.split(':').next().unwrap_or_default();
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    assert!(!host.is_empty(), "{name} must name a host");
    assert!(
        host != "relay.fo76.chat",
        "{name} must not name the Prod relay"
    );
    assert!(
        path_allowed || path.is_empty(),
        "{name} must not have a path"
    );
    assert!(
        !url.contains(|c: char| c.is_whitespace() || "@?#\\".contains(c)),
        "{name} must have no credentials, query or fragment"
    );
}

#[cfg(feature = "desktop")]
fn desktop() {
    let parse = |json: &str| -> serde_json::Value {
        serde_json::from_str(json).expect("invalid Tauri config")
    };
    let base = parse(include_str!("tauri.conf.json"));
    let overlay = parse(&std::env::var("TAURI_CONFIG").unwrap_or_else(|_| "{}".into()));
    let field = |key| overlay.get(key).or(base.get(key)).and_then(|v| v.as_str());
    let identity = (
        field("identifier"),
        field("productName"),
        field("version").map(|version| version.contains('-')),
    );
    let expected = if cfg!(feature = "prod") {
        ("text-chat-overlay", "Text Chat Overlay", false)
    } else {
        ("text-chat-overlay.dev", "Text Chat Overlay Dev", true)
    };
    assert_eq!(
        identity,
        (Some(expected.0), Some(expected.1), Some(expected.2)),
        "channel feature and Tauri config must match"
    );
    // The relay gets the crate version, the packages get the Tauri version.
    assert_eq!(
        field("version").and_then(|version| version.split('-').next()),
        Some(env!("CARGO_PKG_VERSION")),
        "raise the version in Cargo.toml, Cargo.lock, tauri.conf.json and tauri.prod.conf.json together"
    );
    let mut commands = vec![
        "subscribe",
        "account",
        "bridge_mod",
        "panel",
        "preferences",
        "binding",
        "navigate",
        "draft",
        "submit",
        "surface",
        "layout",
        "gesture",
        "open_link",
    ];
    if cfg!(feature = "perf-probes") {
        commands.push("probe");
    }
    let manifest = tauri_build::AppManifest::new().commands(commands.leak());
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Tauri build failed");
}
