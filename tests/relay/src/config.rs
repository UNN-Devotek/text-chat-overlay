use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use std::{env, net::SocketAddr, path::PathBuf, str::FromStr};
use tokio_rustls::TlsAcceptor;

pub struct Config {
    pub bind: SocketAddr,
    pub tls: Option<(PathBuf, PathBuf)>,
    pub access_code: String,
    pub token_key: String,
    pub token_ttl_s: u64,
    pub renew_before_s: u64,
    pub session_s: u64,
    pub ping_s: u64,
    pub history: usize,
    pub max_connections: usize,
    pub rate_per_10s: usize,
    pub bot_interval_s: u64,
    pub simulate_peers: bool,
}

fn read<T: FromStr>(key: &'static str, default: T) -> Result<T, &'static str> {
    match env::var(key) {
        Ok(v) => v.parse().map_err(|_| key),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(_) => Err(key),
    }
}
impl Config {
    pub fn new(access_code: String, token_key: String) -> Self {
        Self {
            bind: ([127, 0, 0, 1], 18443).into(),
            tls: None,
            access_code,
            token_key,
            token_ttl_s: 3600,
            renew_before_s: 300,
            session_s: 3600,
            ping_s: 30,
            history: 50,
            max_connections: 50,
            rate_per_10s: 20,
            bot_interval_s: 0,
            simulate_peers: false,
        }
    }
    pub fn from_env() -> Result<Self, &'static str> {
        let mut config = Self::new(
            read("TCO_MOCK_ACCESS_CODE", String::new())?,
            read("TCO_MOCK_TOKEN_KEY", String::new())?,
        );
        config.bind = read("TCO_MOCK_BIND", config.bind)?;
        config.tls = match (
            env::var_os("TCO_MOCK_TLS_CERT"),
            env::var_os("TCO_MOCK_TLS_KEY"),
        ) {
            (Some(cert), Some(key)) => Some((cert.into(), key.into())),
            (None, None) => None,
            _ => return Err("TCO_MOCK_TLS_CERT and TCO_MOCK_TLS_KEY"),
        };
        config.token_ttl_s = read("TCO_MOCK_TOKEN_TTL_S", config.token_ttl_s)?;
        config.renew_before_s = read("TCO_MOCK_RENEW_BEFORE_S", config.renew_before_s)?;
        config.session_s = read("TCO_MOCK_SESSION_S", config.session_s)?;
        config.ping_s = read("TCO_MOCK_PING_S", config.ping_s)?;
        config.history = read("TCO_MOCK_HISTORY", config.history)?;
        config.max_connections = read("TCO_MOCK_MAX_CONNECTIONS", config.max_connections)?;
        config.rate_per_10s = read("TCO_MOCK_RATE_PER_10S", config.rate_per_10s)?;
        config.bot_interval_s = read("TCO_MOCK_BOT_INTERVAL_S", config.bot_interval_s)?;
        config.simulate_peers = read("TCO_MOCK_SIMULATE_PEERS", false)?;
        config.validate()?;
        Ok(config)
    }
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        for (ok, key) in [
            (
                self.access_code.chars().count() >= 12,
                "TCO_MOCK_ACCESS_CODE",
            ),
            (self.token_key.chars().count() >= 32, "TCO_MOCK_TOKEN_KEY"),
            (
                (1..=31536000).contains(&self.token_ttl_s),
                "TCO_MOCK_TOKEN_TTL_S",
            ),
            (
                self.renew_before_s < self.token_ttl_s,
                "TCO_MOCK_RENEW_BEFORE_S",
            ),
            (
                (1..=31536000).contains(&self.session_s),
                "TCO_MOCK_SESSION_S",
            ),
            ((1..=31536000).contains(&self.ping_s), "TCO_MOCK_PING_S"),
            (self.history <= 1000, "TCO_MOCK_HISTORY"),
            (
                (1..=256).contains(&self.max_connections),
                "TCO_MOCK_MAX_CONNECTIONS",
            ),
            (
                (1..=10000).contains(&self.rate_per_10s),
                "TCO_MOCK_RATE_PER_10S",
            ),
            (self.bot_interval_s <= 31536000, "TCO_MOCK_BOT_INTERVAL_S"),
        ] {
            if !ok {
                return Err(key);
            }
        }
        Ok(())
    }
    pub(crate) fn acceptor(&self) -> Result<Option<TlsAcceptor>, &'static str> {
        let Some((cert, key)) = &self.tls else {
            return Ok(None);
        };
        let chain = CertificateDer::pem_file_iter(cert)
            .map_err(|_| "TCO_MOCK_TLS_CERT")?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "TCO_MOCK_TLS_CERT")?;
        let key = PrivateKeyDer::from_pem_file(key).map_err(|_| "TCO_MOCK_TLS_KEY")?;
        #[allow(deprecated)] // The overlay requires the ring provider.
        let config = rustls::ServerConfig::builder_with_provider(
            rustls::crypto::ring::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .map_err(|_| "TCO_MOCK_TLS_CERT")?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|_| "TCO_MOCK_TLS_CERT or TCO_MOCK_TLS_KEY")?;
        Ok(Some(TlsAcceptor::from(std::sync::Arc::new(config))))
    }
}
