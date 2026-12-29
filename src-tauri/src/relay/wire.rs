//! Typed messages of the relay protocol. Raw JSON and close text never leave this module.

use secrecy::SecretString;
use std::time::Duration;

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
    Message {
        message: OutgoingMessage,
        /// The players that a Local or Party message is for.
        players: Vec<String>,
    },
    JoinServer(World),
    /// The other players on the server.
    ServerList {
        wanted: bool,
        players: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct World {
    pub id: u64,
    pub details: Option<WorldDetails>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldDetails {
    pub world_type: u32,
    pub world_region: u32,
    pub is_owner: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutgoingMessage {
    pub channel: Channel,
    pub message: String,
    pub whisper_target: Option<String>,
}

/// The relay leaves out a value to keep the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerListSchedule {
    pub period: Option<Duration>,
    pub jitter: Option<Duration>,
}

#[derive(Clone, Debug)]
pub enum ServerFrame {
    AuthError(AuthErrorCode),
    Error(ErrorCode),
    /// Invalid playback rows are already removed.
    Connected {
        playback: Vec<IncomingMessage>,
        moderator: bool,
    },
    Config(PlayerListSchedule),
    NewAuthToken {
        token: SecretString,
        expires_ms: i64,
    },
    SignedIn(Credential),
    Message(IncomingMessage),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthErrorCode {
    Invalid,
    Expired,
    /// Not on the wire. The relay answers an unknown account with chat.
    Unregistered,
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
    pub msg_color: Option<String>,
    pub whisper_target: Option<String>,
    pub has_mention: bool,
}
