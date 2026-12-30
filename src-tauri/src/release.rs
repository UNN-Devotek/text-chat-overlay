//! Asks GitHub for the version of the latest release.

use std::{io, sync::Arc, time::Duration};

use rustls::{ClientConfig, RootCertStore, pki_types::ServerName};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};
use tokio_rustls::TlsConnector;

use crate::relay::transport::dial;

pub const PAGE: &str = "https://github.com/UNN-Devotek/text-chat-overlay/releases/latest";
pub const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

const HOST: &str = "github.com";
const LIMIT: Duration = Duration::from_secs(15);
const MAX_HEAD: u64 = 16 * 1024;

/// The version of the latest release if it is newer than this build.
pub async fn update() -> Option<String> {
    match timeout(LIMIT, head()).await {
        Ok(Ok(head)) => newer(latest(&head)?, env!("CARGO_PKG_VERSION")),
        Ok(Err(_)) | Err(_) => {
            log::info!("latest release unknown");
            None
        }
    }
}

/// The page of the latest release redirects to the page of its tag.
#[allow(deprecated)] // The pinned rustls features select ring for every client.
async fn head() -> io::Result<String> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(HOST).map_err(io::Error::other)?;
    let stream = dial(HOST, 443).await?;
    let mut stream = TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await?;
    let path = PAGE.trim_start_matches("https://github.com");
    let request = format!(
        "HEAD {path} HTTP/1.1\r\nHost: {HOST}\r\nUser-Agent: text-chat-overlay\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await?;
    let mut head = Vec::new();
    let mut limited = stream.take(MAX_HEAD);
    while !head.ends_with(b"\r\n\r\n") {
        if limited.read_buf(&mut head).await? == 0 {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

fn latest(head: &str) -> Option<&str> {
    let address = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("location").then(|| value.trim())
    })?;
    address
        .strip_prefix(PAGE.strip_suffix("latest")?)?
        .strip_prefix("tag/v")
}

fn newer(version: &str, current: &str) -> Option<String> {
    (numbers(version)? > numbers(current)?).then(|| version.to_owned())
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Option<Vec<u32>> = version.split('.').map(|part| part.parse().ok()).collect();
    parts?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_release_of_this_repository_counts() {
        let head = |address: &str| format!("HTTP/1.1 302 Found\r\nlocation: {address}\r\n\r\n");
        let tag = PAGE.replace("latest", "tag/v1.10.0");
        assert_eq!(latest(&head(&tag)), Some("1.10.0"));
        for other in [
            PAGE.trim_end_matches("/latest"),
            "https://github.com/other/text-chat-overlay/releases/tag/v9.0.0",
        ] {
            assert_eq!(latest(&head(other)), None);
        }
        assert_eq!(newer("1.10.0", "1.9.2").as_deref(), Some("1.10.0"));
        for version in ["1.9.2", "1.9.1", "2.0.0-dev.1", "2.0", "x"] {
            assert_eq!(newer(version, "1.9.2"), None, "{version}");
        }
    }

    #[tokio::test]
    #[ignore = "needs the network"]
    async fn github_answers() {
        assert!(head().await.unwrap().starts_with("HTTP/1.1 302"));
    }
}
