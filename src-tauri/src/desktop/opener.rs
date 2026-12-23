use crate::{format, ipc::types::Code};

pub struct Destination(#[cfg_attr(not(feature = "desktop"), allow(dead_code))] url::Url);

impl Destination {
    pub fn new(address: &str) -> Result<Self, Code> {
        format::web_url(address).map(Self).ok_or(Code::Denied)
    }

    #[cfg(feature = "desktop")]
    pub fn open(self, app: &tauri::AppHandle) -> Result<(), Code> {
        use tauri_plugin_opener::OpenerExt;
        app.opener()
            .open_url(self.0.to_string(), None::<&str>)
            .map_err(|_| Code::Native)
    }
}

#[cfg(feature = "desktop")]
pub fn open_log_folder(
    app: &tauri::AppHandle,
    resolved_log_file: &std::path::Path,
) -> Result<(), Code> {
    use tauri_plugin_opener::OpenerExt;
    let directory = resolved_log_file
        .parent()
        .filter(|p| p.is_absolute())
        .and_then(|p| p.to_str())
        .ok_or(Code::Invalid)?;
    app.opener()
        .open_path(directory, None::<&str>)
        .map_err(|_| Code::Native)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricts_chat_authority_and_scheme() {
        for url in [
            "file:///x",
            "https:///",
            "https://u:p@example.org",
            "https://@example.org",
            "http://x\ny",
            "https://example.org:99999",
            "https://x\\@y",
        ] {
            assert!(Destination::new(url).is_err(), "{url}");
        }
        assert!(Destination::new("http://[::1]:8080/path?q=@#part").is_ok());
    }
    #[test]
    fn opens_the_parsed_address() {
        let dest = Destination::new("https://EXAMPLE.org/café#part").unwrap();
        assert_eq!(dest.0.as_str(), "https://example.org/caf%C3%A9#part");
        assert!(Destination::new("https://example.org/\u{2066}").is_err());
    }
}
