fn main() {
    #[cfg(feature = "desktop")]
    desktop();
}

#[cfg(feature = "desktop")]
fn desktop() {
    println!("cargo:rerun-if-env-changed=TAURI_CONFIG");
    let overlay = std::env::var("TAURI_CONFIG").unwrap_or_else(|_| "{}".into());
    let config: serde_json::Value = serde_json::from_str(&overlay).expect("invalid Tauri overlay");
    let identifier = config["identifier"]
        .as_str()
        .unwrap_or("text-chat-overlay.dev");
    let expected = if cfg!(feature = "prod") {
        "text-chat-overlay"
    } else {
        "text-chat-overlay.dev"
    };
    assert_eq!(
        identifier, expected,
        "channel feature and Tauri config must match"
    );
    let manifest = tauri_build::AppManifest::new().commands(&[]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Tauri build failed");
}
