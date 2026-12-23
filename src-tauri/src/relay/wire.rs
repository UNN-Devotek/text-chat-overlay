//! Typed messages of the relay protocol. Raw JSON and close text never leave this module.

use secrecy::SecretString;

use crate::{account::Credential, ids::Channel};

#[derive(Clone, Debug)]
pub enum ClientFrame {
    Auth {
        credential: Credential,
        last_msg_got: Option<i64>,
    },
    SignIn {
        code: SecretString,
        code_verifier: SecretString,
    },
    Message(OutgoingMessage),
    /// `None` clears the context of the connection.
    GameContext(Option<GameContext>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutgoingMessage {
    pub channel: Channel,
    pub message: String,
    pub whisper_target: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameContext {
    pub world: String,
    pub age_ms: u64,
    pub name: String,
    pub server: Vec<String>,
    pub party: Option<Vec<String>>,
    pub nearby: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub enum ServerFrame {
    AuthError(AuthErrorCode),
    Error(ErrorCode),
    /// Invalid playback rows are already removed.
    Connected {
        playback: Vec<IncomingMessage>,
    },
    Config,
    NewAuthToken {
        token: SecretString,
        expires_ms: i64,
    },
    SignedIn(Credential),
    Message(IncomingMessage),
    GameContextState {
        world: String,
        channels: Vec<Channel>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthErrorCode {
    Invalid,
    Expired,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    Unsupported,
    Other,
}

/// Untrusted text. Colors are not validated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncomingMessage {
    pub timestamp: i64,
    pub channel: Channel,
    pub sender: String,
    pub message: String,
    pub tag: Option<String>,
    pub tag_color: Option<String>,
    pub color: Option<String>,
    pub whisper_target: Option<String>,
    pub has_mention: bool,
}
