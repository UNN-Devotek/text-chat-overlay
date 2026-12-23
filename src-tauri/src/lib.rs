pub mod account;
#[cfg(feature = "desktop")]
pub mod app;
pub mod bridge;
pub mod chat;
pub mod desktop;
pub mod diagnostics;
pub mod format;
pub mod ipc;
pub mod lifecycle;
pub mod platform;
pub mod relay;
pub mod session;
pub mod settings;
pub mod storage;
pub mod window;

#[cfg(all(feature = "prod", feature = "loopback-relay"))]
compile_error!("loopback-relay is Dev only");

pub const PORTABLE: bool = cfg!(feature = "portable");
pub const CHANNEL: &str = if cfg!(feature = "prod") {
    "Prod"
} else {
    "Dev"
};
pub const RELAY_URL: Option<&str> = if cfg!(feature = "prod") {
    Some("wss://relay.fo76.chat")
} else if cfg!(feature = "loopback-relay") {
    Some("wss://localhost:18443")
} else {
    None
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_routing() {
        match CHANNEL {
            "Dev" if cfg!(feature = "loopback-relay") => {
                assert_eq!(RELAY_URL, Some("wss://localhost:18443"));
            }
            "Dev" => assert_eq!(RELAY_URL, None),
            "Prod" => {
                assert_eq!(RELAY_URL, Some("wss://relay.fo76.chat"));
            }
            _ => panic!("unknown channel"),
        }
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn app_commands_need_a_grant() {
        let manifests = include_str!(concat!(env!("OUT_DIR"), "/acl-manifests.json"));
        assert!(manifests.contains("\"__app-acl__\""));
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn packaged_identity_matches_channel() {
        let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
        let info = context.package_info();
        let dev = CHANNEL == "Dev";
        assert_eq!(info.name.ends_with(" Dev"), dev);
        assert_eq!(info.version.pre.is_empty(), !dev);
        assert_eq!(
            info.version.to_string().split('-').next(),
            Some(env!("CARGO_PKG_VERSION"))
        );
    }
}
