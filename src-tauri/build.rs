fn main() {
    #[cfg(feature = "desktop")]
    desktop();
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
    let manifest = tauri_build::AppManifest::new().commands(&[]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Tauri build failed");
}
