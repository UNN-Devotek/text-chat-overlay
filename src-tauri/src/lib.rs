pub mod account;
#[cfg(feature = "desktop")]
pub mod app;
pub mod bridge;
pub mod chat;
pub mod config;
pub mod desktop;
pub mod diagnostics;
pub mod format;
pub mod ids;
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

#[cfg(test)]
mod tests {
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
        let dev = crate::config::CHANNEL == "dev";
        assert_eq!(info.name.ends_with(" Dev"), dev);
        assert_eq!(info.version.pre.is_empty(), !dev);
        assert_eq!(
            info.version.to_string().split('-').next(),
            Some(env!("CARGO_PKG_VERSION"))
        );
    }
}

pub fn trace() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    format!("{}.{:03}", now / 1000 % 1000, now % 1000)
}
