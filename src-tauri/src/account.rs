use secrecy::SecretString;

use crate::ids::PlayerId;

#[derive(Clone, Debug)]
pub struct Credential {
    pub id: PlayerId,
    pub token: SecretString,
    /// Unix milliseconds. Informs the player only and never blocks an attempt.
    pub expires_ms: i64,
}
