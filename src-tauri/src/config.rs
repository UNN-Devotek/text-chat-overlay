//! Values fixed at compile time. `build.rs` validates the environment variables.

pub const CHANNEL: &str = if cfg!(feature = "prod") {
    "prod"
} else {
    "dev"
};
pub const PORTABLE: bool = cfg!(feature = "portable");

/// GitHub Actions sets the variable. A release tag names the same commit.
pub const COMMIT: &str = match option_env!("GITHUB_SHA") {
    Some(commit) => commit,
    None => "local",
};

pub const RELAY_URL: Option<&str> = if cfg!(feature = "prod") {
    Some("wss://relay.fo76.chat")
} else if cfg!(feature = "loopback-relay") {
    Some("wss://localhost:18443")
} else {
    nonempty(option_env!("TCO_DEV_RELAY_URL"))
};

/// Sign-in ends on the relay, so it needs one.
pub const SIGN_IN_URL: Option<&str> = if cfg!(feature = "prod") || RELAY_URL.is_none() {
    None
} else if cfg!(feature = "loopback-relay") {
    Some("https://localhost:18443/signin")
} else {
    nonempty(option_env!("TCO_DEV_SIGN_IN_URL"))
};

/// A Dev build must never name the Prod file.
pub const TOKEN_FILE: &str = if cfg!(feature = "prod") {
    "textchat.json"
} else {
    "textchat-dev.json"
};

const fn nonempty(value: Option<&'static str>) -> Option<&'static str> {
    match value {
        Some(text) if !text.is_empty() => value,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_channel_keeps_its_own_relay_and_token_file() {
        if cfg!(feature = "prod") {
            assert_eq!(RELAY_URL, Some("wss://relay.fo76.chat"));
            assert_eq!((SIGN_IN_URL, TOKEN_FILE), (None, "textchat.json"));
        } else {
            assert!(!RELAY_URL.is_some_and(|url| url.contains("relay.fo76.chat")));
            assert_eq!(TOKEN_FILE, "textchat-dev.json");
        }
        if cfg!(feature = "loopback-relay") {
            assert_eq!(RELAY_URL, Some("wss://localhost:18443"));
        }
    }
}
