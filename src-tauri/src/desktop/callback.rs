//! Loopback listener for the return from the sign-in page. Never log a request.

use std::{io, net::Ipv4Addr, time::Duration};

use futures_util::{StreamExt, stream::FuturesUnordered};
use secrecy::SecretString;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);
/// Browsers open spare connections that never send a request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CONNECTIONS: usize = 16;
const MAX_REQUEST: usize = 8192;
const PAGE: &str = "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
<title>Text Chat Overlay</title>\
<p>You can close this page and return to the overlay.</p></html>";

pub struct Listener {
    socket: TcpListener,
    port: u16,
}

enum Return {
    Code(SecretString),
    Refused,
}

impl Listener {
    pub async fn bind() -> io::Result<Self> {
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = socket.local_addr()?.port();
        Ok(Self { socket, port })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the code, or `None` after 5 minutes or a refusal by the page. Dropping the
    /// future closes the listener.
    pub async fn wait(self, state: &str) -> Option<SecretString> {
        match timeout(SIGN_IN_TIMEOUT, self.accept(state)).await {
            Ok(Return::Code(code)) => Some(code),
            Ok(Return::Refused) | Err(_) => None,
        }
    }

    async fn accept(&self, state: &str) -> Return {
        let mut connections = FuturesUnordered::new();
        loop {
            tokio::select! {
                accepted = self.socket.accept(), if connections.len() < MAX_CONNECTIONS => {
                    match accepted {
                        Ok((stream, _)) => connections.push(serve(stream, state)),
                        Err(_) => sleep(Duration::from_millis(100)).await,
                    }
                }
                Some(served) = connections.next(), if !connections.is_empty() => {
                    if let Some(result) = served {
                        return result;
                    }
                }
            }
        }
    }
}

async fn serve(mut stream: TcpStream, state: &str) -> Option<Return> {
    let result = timeout(REQUEST_TIMEOUT, read_head(&mut stream))
        .await
        .ok()?
        .ok()
        .and_then(|head| parse(&head, state));
    let (status, page) = match result {
        Some(_) => ("200 OK", PAGE),
        None => ("404 Not Found", ""),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nContent-Security-Policy: default-src 'none'\r\n\
         Referrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    // The code counts even if the browser is already gone.
    let _ = timeout(REQUEST_TIMEOUT, async {
        stream.write_all(response.as_bytes()).await?;
        stream.shutdown().await
    })
    .await;
    result
}

async fn read_head(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = Vec::new();
    let mut limited = stream.take(MAX_REQUEST as u64);
    while !head.ends_with(b"\r\n\r\n") {
        if limited.read_buf(&mut head).await? == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(head)
}

fn parse(head: &[u8], state: &str) -> Option<Return> {
    let line = std::str::from_utf8(head).ok()?.lines().next()?;
    let mut words = line.split(' ');
    let (method, target, version) = (words.next()?, words.next()?, words.next()?);
    if method != "GET" || !version.starts_with("HTTP/1.") || words.next().is_some() {
        return None;
    }
    let query = target.strip_prefix("/callback?")?;
    if single(query, "state")?? != state {
        return None;
    }
    match (single(query, "code")?, single(query, "error")?) {
        (Some(code), None) if !code.is_empty() => Some(Return::Code(code.into())),
        (None, Some(_)) => Some(Return::Refused),
        _ => None,
    }
}

/// The outer `None` marks a repeated or malformed parameter.
fn single(query: &str, name: &str) -> Option<Option<String>> {
    let mut values = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, _)| *key == name);
    let Some((_, value)) = values.next() else {
        return Some(None);
    };
    if values.next().is_some() {
        return None;
    }
    decode(value).map(Some)
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => {
                let high = char::from(rest.next()?).to_digit(16)?;
                let low = char::from(rest.next()?).to_digit(16)?;
                u8::try_from(high * 16 + low).ok()?
            }
            other => other,
        });
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    fn code(request: &str) -> Option<Option<String>> {
        let head = format!("{request} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        parse(head.as_bytes(), "s1").map(|result| match result {
            Return::Code(code) => Some(code.expose_secret().to_owned()),
            Return::Refused => None,
        })
    }

    #[test]
    fn accepts_only_the_expected_request() {
        let accepted = Some(Some("a b/c".to_owned()));
        assert_eq!(code("GET /callback?code=a+b%2Fc&state=s1"), accepted);
        assert_eq!(code("GET /callback?state=s1&error=denied"), Some(None));
        for request in [
            "POST /callback?code=a&state=s1",
            "GET /callback",
            "GET /other?code=a&state=s1",
            "GET /callback/?code=a&state=s1",
            "GET /callback?code=a",
            "GET /callback?code=a&state=s2",
            "GET /callback?error=denied&state=s2",
            "GET /callback?code=a&state=s1&state=s1",
            "GET /callback?code=a&code=b&state=s1",
            "GET /callback?code=a&error=b&state=s1",
            "GET /callback?code=&state=s1",
            "GET /callback?code=%G0&state=s1",
            "GET /callback?state=s1",
            "GET /callback?code=a&state=s1 x",
        ] {
            assert_eq!(code(request), None, "{request}");
        }
    }

    // The runtime comes only with Tauri.
    #[cfg(feature = "desktop")]
    mod socket {
        use super::*;

        async fn get(port: u16, target: &str) -> io::Result<String> {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
            let request = format!("GET {target} HTTP/1.1\r\n\r\n");
            stream.write_all(request.as_bytes()).await?;
            let mut response = String::new();
            stream.read_to_string(&mut response).await?;
            Ok(response)
        }

        #[tokio::test]
        async fn closes_after_the_matching_request() {
            let listener = Listener::bind().await.unwrap();
            let port = listener.port();
            let browser = async {
                let idle = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                    .await
                    .unwrap();
                let wrong = get(port, "/callback?code=a&state=s2").await.unwrap();
                assert!(wrong.starts_with("HTTP/1.1 404 "));
                let right = get(port, "/callback?code=a&state=s1").await.unwrap();
                assert!(right.starts_with("HTTP/1.1 200 ") && right.ends_with(PAGE));
                drop(idle);
            };
            let (code, ()) = tokio::join!(listener.wait("s1"), browser);
            assert_eq!(code.unwrap().expose_secret(), "a");
            assert!(get(port, "/callback?code=a&state=s1").await.is_err());
        }

        #[tokio::test]
        async fn cancelling_closes_the_listener() {
            let listener = Listener::bind().await.unwrap();
            let port = listener.port();
            let waiting = timeout(Duration::from_millis(20), listener.wait("s1")).await;
            assert!(waiting.is_err());
            assert!(get(port, "/").await.is_err());
        }
    }
}
