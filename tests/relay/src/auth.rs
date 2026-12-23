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
    collections::{HashMap, HashSet},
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
    #[serde(default)]
    game: bool,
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
    pub displaced: HashSet<u64>,
    pub accounts: HashMap<u64, Account>,
}

fn account_id(name: &str) -> u64 {
    digest(&SHA256, norm(name).as_bytes()).as_ref()[..6]
        .iter()
        .fold(0u64, |n, b| n * 256 + u64::from(*b))
        + 1
}
impl Config {
    fn key(&self) -> hmac::Key {
        hmac::Key::new(hmac::HMAC_SHA256, self.token_key.as_bytes())
    }
    pub fn mint(&self, name: &str, expired: bool) -> Token {
        let id = account_id(name);
        self.issue(
            id,
            name,
            false,
            if expired {
                0
            } else {
                now() + self.token_ttl_s * 1000
            },
        )
    }
    pub fn issue(&self, id: u64, name: &str, game: bool, expires_at: u64) -> Token {
        let body = B64.encode(
            serde_json::json!({"id":id,"name":name,"expiry":expires_at,"game":game}).to_string(),
        );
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
pub struct Login {
    pub id: u64,
    pub expires_at: u64,
    pub issued: Option<String>,
}
impl Auth {
    pub fn owner(&self, name: &str) -> Option<u64> {
        let target = norm(name);
        self.accounts
            .iter()
            .find_map(|(&id, account)| (norm(&account.name) == target).then_some(id))
    }
    pub fn sign_in_id(&self, name: &str) -> Option<u64> {
        if let Some(id) = self.owner(name) {
            return Some(id);
        }
        let id = account_id(name);
        (!self.accounts.contains_key(&id) && !self.displaced.contains(&id)).then_some(id)
    }
    fn exchange(&mut self, frame: &Value) -> Option<String> {
        let grant = self.grants.remove(frame["code"].as_str()?)?;
        let verifier = frame["code_verifier"].as_str()?;
        (grant.until > Instant::now()
            && (43..=128).contains(&verifier.len())
            && verifier
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
            && equal(&hash(verifier), &grant.challenge))
        .then_some(grant.name)
    }
}
impl crate::chat::Hub {
    pub fn login(
        &mut self,
        connection: u64,
        config: &Config,
        frame: &Value,
    ) -> Result<Login, &'static str> {
        let bad = "invalid";
        let claims = match frame["type"].as_str() {
            Some("auth") => config.verify(frame).ok_or(bad)?,
            Some("signIn") => {
                let name = self.auth.exchange(frame).ok_or(bad)?;
                let id = self.auth.sign_in_id(&name).ok_or(bad)?;
                Claims {
                    id,
                    name,
                    game: false,
                    expiry: now() + config.token_ttl_s * 1000,
                }
            }
            _ => return Err(bad),
        };
        if claims.expiry <= now() {
            return Err("expired");
        }
        let id = claims.id;
        if self.auth.displaced.contains(&id) {
            return Err(bad);
        }
        if !self.auth.accounts.contains_key(&id) {
            if self.auth.accounts.len() + self.auth.displaced.len() >= 4096 {
                return Err(bad);
            }
            if let Some(owner) = self.auth.owner(&claims.name) {
                if !claims.game || self.auth.accounts[&owner].game {
                    return Err(bad);
                }
                self.displace(owner);
            }
            self.auth.accounts.insert(
                id,
                Account {
                    name: claims.name,
                    game: claims.game,
                },
            );
        } else if claims.game
            && !self.auth.accounts[&id].game
            && !self.claim(connection, id, &claims.name)
        {
            return Err(bad);
        }
        let account = &self.auth.accounts[&id];
        let issued = (frame["type"] == "signIn").then(|| {
            config
                .issue(id, &account.name, account.game, claims.expiry)
                .token
        });
        Ok(Login {
            id,
            expires_at: claims.expiry,
            issued,
        })
    }
}
