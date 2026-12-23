use crate::{format, ipc::types::Code};

pub struct Destination(#[cfg_attr(not(feature = "desktop"), allow(dead_code))] url::Url);

impl Destination {
    pub fn new(address: &str) -> Result<Self, Code> {
        format::web_url(address).map(Self).ok_or(Code::Denied)
    }

    #[cfg(feature = "desktop")]
    pub fn open(self) -> Result<(), Code> {
        launch(self.0.as_str())
    }
}

#[cfg(feature = "desktop")]
pub fn open_folder(folder: &std::path::Path) -> Result<(), Code> {
    launch(folder.to_str().ok_or(Code::Invalid)?)
}

#[cfg(all(feature = "desktop", target_os = "linux"))]
fn launch(target: &str) -> Result<(), Code> {
    crate::platform::linux::command::open(target).map_err(|_| Code::Native)
}

#[cfg(all(feature = "desktop", windows))]
fn launch(target: &str) -> Result<(), Code> {
    tauri_plugin_opener::open_url(target, None::<&str>).map_err(|_| Code::Native)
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
