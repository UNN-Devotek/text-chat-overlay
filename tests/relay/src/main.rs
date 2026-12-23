use mock_relay::{Config, MockRelay};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Duration, timeout},
};

async fn health(mut addr: std::net::SocketAddr) -> io::Result<()> {
    if addr.ip().is_unspecified() {
        addr.set_ip(if addr.is_ipv4() {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            IpAddr::V6(Ipv6Addr::LOCALHOST)
        })
    }
    let mut stream = TcpStream::connect(addr).await?;
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await?;
    let mut response = String::new();
    stream.take(4096).read_to_string(&mut response).await?;
    if response.starts_with("HTTP/1.1 200 ") && response.ends_with("\r\n\r\nok") {
        Ok(())
    } else {
        Err(io::Error::other("health check failed"))
    }
}
#[tokio::main]
async fn main() -> io::Result<()> {
    let c = Config::from_env().map_err(io::Error::other)?;
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return timeout(Duration::from_secs(3), health(c.bind)).await?;
    }
    let relay = MockRelay::start(c).await?;
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate())?;
        tokio::select! {r=tokio::signal::ctrl_c()=>r?,_=term.recv()=>{}}
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await?;
    relay.shutdown().await.map_err(io::Error::other)
}
