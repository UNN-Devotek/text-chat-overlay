use crate::{
    Shared,
    auth::{Grant, constant_time_equal, random_code, valid_name},
};
use axum::{
    Form,
    extract::{Query, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use tokio::time::{Duration, Instant};

#[derive(Deserialize)]
pub struct Request {
    redirect_uri: String,
    state: String,
    code_challenge: String,
    code_challenge_method: String,
}
#[derive(Deserialize)]
pub struct Entry {
    name: Option<String>,
    access_code: Option<String>,
    action: Option<String>,
}

impl Request {
    fn validate(&self) -> Result<(), StatusCode> {
        let port = self
            .redirect_uri
            .strip_prefix("http://127.0.0.1:")
            .and_then(|part| part.strip_suffix("/callback"))
            .and_then(|part| part.parse::<u16>().ok())
            .ok_or(StatusCode::BAD_REQUEST)?;
        if port == 0
            || self.redirect_uri != format!("http://127.0.0.1:{port}/callback")
            || self.state.is_empty()
            || self.state.len() > 512
            || self.code_challenge_method != "S256"
            || self.code_challenge.len() != 43
            || !self
                .code_challenge
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err(StatusCode::BAD_REQUEST);
        }
        Ok(())
    }
    fn redirect(&self, key: &str, value: &str) -> Response {
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair(key, value)
            .append_pair("state", &self.state)
            .finish();
        Redirect::to(&format!("{}?{query}", self.redirect_uri)).into_response()
    }
}
pub async fn page(Query(query): Query<Request>) -> Result<Response, StatusCode> {
    query.validate()?;
    Ok(form(&query, ""))
}
fn refuse(query: &Request, status: StatusCode, problem: &'static str) -> Response {
    (status, form(query, problem)).into_response()
}
fn form(query: &Request, problem: &'static str) -> Response {
    let policy = format!(
        "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self' {}",
        query.redirect_uri
    );
    ([(header::CONTENT_SECURITY_POLICY,policy),(header::REFERRER_POLICY,"no-referrer".into()),(header::CACHE_CONTROL,"no-store".into())],Html(format!(r#"<!doctype html><html lang="en"><meta charset="utf-8"><title>Text Chat test server</title>
<h1>Text Chat test server</h1><p>Use a fictional player name and the test access code. Never enter real credentials.</p>
<p role="alert">{problem}</p>
<form method="post" autocomplete="off">
<label>Player name <input name="name" maxlength="64" required></label>
<label>Test access code <input name="access_code" type="password" required></label>
<button name="action" value="signin">Sign in</button>
<button name="action" value="cancel" formnovalidate>Cancel</button></form></html>"#))).into_response()
}
pub async fn submit(
    State(server): State<Shared>,
    Query(query): Query<Request>,
    axum::Extension(peer): axum::Extension<std::net::IpAddr>,
    headers: axum::http::HeaderMap,
    Form(entry): Form<Entry>,
) -> Result<Response, StatusCode> {
    query.validate()?;
    if entry.action.as_deref() == Some("cancel") {
        return Ok(query.redirect("error", "access_denied"));
    }
    let mut hub = server.hub.lock().await;
    let address = headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|value| value.to_str().ok()?.rsplit(',').next()?.trim().parse().ok())
        .unwrap_or(peer);
    hub.attempts
        .retain(|_, rate| rate.start.elapsed() < Duration::from_secs(10));
    if (hub.attempts.len() >= 1024 && !hub.attempts.contains_key(&address))
        || !hub.attempts.entry(address).or_default().allow(30)
    {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if !constant_time_equal(
        &server.config.access_code,
        &entry.access_code.unwrap_or_default(),
    ) {
        return Ok(refuse(
            &query,
            StatusCode::FORBIDDEN,
            "The access code is wrong.",
        ));
    }
    let name = entry.name.unwrap_or_default().trim().to_owned();
    if !valid_name(&name) {
        return Ok(refuse(
            &query,
            StatusCode::BAD_REQUEST,
            "This player name is not valid.",
        ));
    }
    if hub.auth.sign_in_id(&name).is_none() {
        return Ok(refuse(
            &query,
            StatusCode::CONFLICT,
            "This player name was replaced by an in-game name. Enter your in-game name.",
        ));
    }
    let now = Instant::now();
    let grants = &mut hub.auth.grants;
    grants.retain(|_, g| g.until > now);
    if grants.len() >= 256 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let code = random_code().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    grants.insert(
        code.clone(),
        Grant {
            name,
            challenge: query.code_challenge.clone(),
            until: now + Duration::from_secs(60),
        },
    );
    Ok(query.redirect("code", &code))
}
