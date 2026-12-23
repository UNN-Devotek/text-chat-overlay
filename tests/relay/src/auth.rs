use crate::Config;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{
    digest::{SHA256, digest},
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;
use tokio::time::Instant;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}
pub fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.encode_utf16().count() <= 64 && !s.chars().any(char::is_control)
}
pub fn hash(s: &str) -> String {
    B64.encode(digest(&SHA256, s.as_bytes()))
}
pub fn equal(a: &str, b: &str) -> bool {
    bool::from(hash(a).as_bytes().ct_eq(hash(b).as_bytes()))
}
pub fn random() -> Option<String> {
    let mut buf = [0; 32];
    SystemRandom::new().fill(&mut buf).ok()?;
    Some(B64.encode(buf))
}
#[derive(Serialize, Deserialize)]
struct Claims {
    id: u64,
    name: String,
    expiry: u64,
}
pub struct Token {
    pub id: u64,
    pub token: String,
    pub expires_at: u64,
}
pub struct Grant {
    pub name: String,
    pub challenge: String,
    pub until: Instant,
}
pub struct Account {
    pub name: String,
    pub game: bool,
}
#[derive(Default)]
pub struct Auth {
    pub grants: HashMap<String, Grant>,
    pub accounts: HashMap<u64, Account>,
}

impl Config {
    fn key(&self) -> hmac::Key {
        hmac::Key::new(hmac::HMAC_SHA256, self.token_key.as_bytes())
    }
    pub fn mint(&self, name: &str, expired: bool) -> Token {
        let id = digest(&SHA256, norm(name).as_bytes()).as_ref()[..6]
            .iter()
            .fold(0u64, |n, b| n * 256 + u64::from(*b))
            + 1;
        self.issue(
            id,
            name,
            if expired {
                0
            } else {
                now() + self.token_ttl_s * 1000
            },
        )
    }
    pub fn issue(&self, id: u64, name: &str, expires_at: u64) -> Token {
        let body =
            B64.encode(serde_json::json!({"id":id,"name":name,"expiry":expires_at}).to_string());
        let mac = hmac::sign(&self.key(), body.as_bytes());
        Token {
            id,
            token: format!("{body}.{}", B64.encode(mac)),
            expires_at,
        }
    }
    fn verify(&self, v: &Value) -> Option<Claims> {
        let (body, sig) = v["token"].as_str()?.split_once('.')?;
        let mac = hmac::sign(&self.key(), body.as_bytes());
        if !equal(&B64.encode(mac), sig) {
            return None;
        }
        let claims: Claims = serde_json::from_slice(&B64.decode(body).ok()?).ok()?;
        (Some(claims.id) == v["id"].as_u64() && valid(&claims.name)).then_some(claims)
    }
}
impl Auth {
    pub fn login(&mut self, c: &Config, v: &Value) -> Result<Token, &'static str> {
        let bad = "invalid";
        let (token, name) = match v["type"].as_str() {
            Some("auth") => {
                let claims = c.verify(v).ok_or(bad)?;
                if claims.expiry <= now() {
                    return Err("expired");
                }
                (
                    Token {
                        id: claims.id,
                        token: String::new(),
                        expires_at: claims.expiry,
                    },
                    claims.name,
                )
            }
            Some("signIn") => {
                let grant = self
                    .grants
                    .remove(v["code"].as_str().ok_or(bad)?)
                    .ok_or(bad)?;
                let verifier = v["code_verifier"].as_str().ok_or(bad)?;
                if grant.until <= Instant::now()
                    || !(43..=128).contains(&verifier.len())
                    || !verifier
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
                    || !equal(&hash(verifier), &grant.challenge)
                {
                    return Err(bad);
                }
                (c.mint(&grant.name, false), grant.name)
            }
            _ => return Err(bad),
        };
        if let Some(a) = self.accounts.get(&token.id) {
            if a.name.is_empty() {
                return Err(bad);
            }
        } else {
            if self.accounts.len() >= 4096
                || self.accounts.values().any(|a| norm(&a.name) == norm(&name))
            {
                return Err(bad);
            }
            self.accounts
                .insert(token.id, Account { name, game: false });
        }
        Ok(token)
    }
}
