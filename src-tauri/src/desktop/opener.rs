use crate::{
    config,
    ipc::types::{ChatSpan, Code, LinkOp, Row, Target},
};
use std::fmt::Write;
use tokio_tungstenite::tungstenite::http::Uri;

pub struct Destination(#[cfg_attr(not(feature = "desktop"), allow(dead_code))] String);

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn web(url: &str) -> Result<Destination, Code> {
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(Code::Denied);
    }
    let (scheme, rest) = url.split_once("://").ok_or(Code::Denied)?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return Err(Code::Denied);
    }
    let authority = rest.split(['/', '?', '#']).next().ok_or(Code::Denied)?;
    let uri = format!("https://{authority}/")
        .parse::<Uri>()
        .map_err(|_| Code::Denied)?;
    let host = uri
        .host()
        .filter(|host| !host.is_empty())
        .ok_or(Code::Denied)?;
    if authority.contains(['@', '%']) || (authority.len() != host.len() && uri.port_u16().is_none())
    {
        return Err(Code::Denied);
    }
    if host.starts_with('[')
        && host
            .trim_matches(['[', ']'])
            .parse::<std::net::Ipv6Addr>()
            .is_err()
    {
        return Err(Code::Denied);
    }
    Ok(Destination(url.to_owned()))
}

pub fn resolve<'a>(
    input: &LinkOp,
    rows: impl IntoIterator<Item = &'a Row>,
) -> Result<Destination, Code> {
    match input {
        LinkOp::App { target } => page(target),
        LinkOp::Chat { key, span } => {
            let row = rows
                .into_iter()
                .find(|row| row.key == *key)
                .ok_or(Code::Stale)?;
            match row.spans.get(*span as usize) {
                Some(ChatSpan::Link { url, .. }) => web(url),
                _ => Err(Code::Denied),
            }
        }
    }
}

fn page(target: &Target) -> Result<Destination, Code> {
    let pages: serde_json::Value =
        serde_json::from_str(include_str!("../../../src/shared/commands.json"))
            .map_err(|_| Code::Unconfigured)?;
    let mut suffix = String::new();
    let name = match target {
        Target::Wiki { term: Some(term) } if !term.trim().is_empty() => {
            let term = term.trim();
            if matches!(term, "." | "..") || term.chars().any(char::is_control) {
                return Err(Code::Invalid);
            }
            suffix = encode(term);
            "wikiSearch"
        }
        Target::Wiki { .. } => "wiki",
        Target::Camp => "camp",
        Target::Minerva => "minerva",
        Target::NukeCodes => "nukecodes",
        Target::ServerStatus => "serverstatus",
        Target::Updates => {
            let id = option_env!("NEXUS_MOD_ID")
                .and_then(|id| id.parse::<u64>().ok())
                .filter(|id| !matches!(id, 0 | 4082))
                .ok_or(Code::Unconfigured)?;
            if !cfg!(feature = "prod") || option_env!("NEXUS_GAME_DOMAIN") != Some("fallout76") {
                return Err(Code::Unconfigured);
            }
            return web(&format!("https://www.nexusmods.com/fallout76/mods/{id}"));
        }
    };
    let base = pages["pages"][name].as_str().ok_or(Code::Unconfigured)?;
    if !base.starts_with("https://") || base.contains(['?', '#']) {
        return Err(Code::Denied);
    }
    web(&format!("{base}{suffix}"))
}

pub fn sign_in(port: u16, state: &str, challenge: &str) -> Result<Destination, Code> {
    let base = config::SIGN_IN_URL.ok_or(Code::Unconfigured)?;
    if port == 0
        || state.is_empty()
        || challenge.is_empty()
        || !base.starts_with("https://")
        || base.contains(['?', '#'])
    {
        return Err(Code::Invalid);
    }
    let callback = encode(&format!("http://127.0.0.1:{port}/callback"));
    web(&format!(
        "{base}?redirect_uri={callback}&state={}&code_challenge={}",
        encode(state),
        encode(challenge)
    ))
}

#[cfg(feature = "desktop")]
impl Destination {
    pub fn open(self, app: &tauri::AppHandle) -> Result<(), Code> {
        use tauri_plugin_opener::OpenerExt;
        let url = tauri::Url::parse(&self.0).map_err(|_| Code::Denied)?;
        if !url.has_host() || !url.username().is_empty() || url.password().is_some() {
            return Err(Code::Denied);
        }
        app.opener()
            .open_url(self.0, None::<&str>)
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
            assert!(web(url).is_err(), "{url}");
        }
        assert!(web("http://[::1]:8080/path?q=@#part").is_ok());
    }
    #[test]
    fn wiki_term_cannot_replace_path_or_query() {
        let wiki = |s: &str| {
            page(&Target::Wiki {
                term: Some(s.into()),
            })
        };
        assert_eq!(
            wiki("a/b ?#%").unwrap().0,
            "https://fallout.wiki/wiki/Special:Search/a%2Fb%20%3F%23%25"
        );
        assert!(wiki("..").is_err());
    }
    #[test]
    fn requires_current_row_and_link_span() {
        use crate::ids::{Channel, Id, Millis};
        let row = Row {
            key: Id(7),
            timestamp: Millis(1),
            channel: Channel::Global,
            sender: String::new(),
            tag: None,
            tag_color: None,
            color: None,
            peer: None,
            spans: vec![
                ChatSpan::Break,
                ChatSpan::Link {
                    label: "label".into(),
                    url: "https://example.org/path".into(),
                },
            ],
            mention: false,
            keyword: false,
            playback: false,
        };
        let open =
            |key, span| resolve(&LinkOp::Chat { key: Id(key), span }, [&row]).map(|dest| dest.0);
        assert_eq!(open(7, 1).unwrap(), "https://example.org/path");
        assert_eq!(open(6, 1), Err(Code::Stale));
        assert_eq!(open(7, 0), Err(Code::Denied));
        assert_eq!(open(7, 2), Err(Code::Denied));
    }
    #[cfg(feature = "loopback-relay")]
    #[test]
    fn callback_query_is_built_locally() {
        assert_eq!(
            sign_in(8080, "a&b", "x").unwrap().0,
            "https://localhost:18443/signin?redirect_uri=http%3A%2F%2F127.0.0.1%3A8080%2Fcallback&state=a%26b&code_challenge=x"
        );
    }
}
