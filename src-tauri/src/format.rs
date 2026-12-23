use crate::{ipc::types::ChatSpan, settings::model::Rgb};
use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, NullCharacterToken, StartTag, TagToken, Token, TokenSink,
    TokenSinkResult, Tokenizer, states::RawKind,
};
use std::cell::RefCell;

#[derive(Default)]
struct Body {
    hidden: Vec<String>,
    text: String,
}

#[derive(Default)]
struct Sink(RefCell<Body>);

impl TokenSink for Sink {
    type Handle = ();
    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut body = self.0.borrow_mut();
        match token {
            CharacterTokens(text) if body.hidden.is_empty() => body.text.push_str(&text),
            NullCharacterToken if body.hidden.is_empty() => body.text.push('\0'),
            TagToken(tag) => {
                let name = tag.name.as_ref();
                if tag.kind != StartTag {
                    if body.hidden.last().is_some_and(|last| last == name) {
                        body.hidden.pop();
                    }
                } else if matches!(
                    name,
                    "script" | "style" | "template" | "iframe" | "object" | "svg" | "math"
                ) {
                    if !tag.self_closing || !matches!(name, "svg" | "math") {
                        body.hidden.push(name.to_owned());
                    }
                    match name {
                        "script" => return TokenSinkResult::RawData(RawKind::ScriptData),
                        "style" | "iframe" => return TokenSinkResult::RawData(RawKind::Rawtext),
                        _ => {}
                    }
                } else if body.hidden.is_empty() && name == "br" {
                    body.text.push('\n');
                }
            }
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

pub fn color(value: Option<&str>) -> Option<Rgb> {
    value?.parse().ok()
}

pub fn tag(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.trim().is_empty())
}

pub fn spans(message: &str) -> Vec<ChatSpan> {
    let input = BufferQueue::default();
    input.push_back(discord(message).into());
    let tokenizer = Tokenizer::new(Sink::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    let text = tokenizer.sink.0.into_inner().text;
    let mut result = Vec::new();
    for (i, line) in text.split(['\n', '\r']).enumerate() {
        if i > 0 {
            result.push(ChatSpan::Break);
        }
        links(line, &mut result);
    }
    result
}

fn discord(message: &str) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        rest = after;
        let token = after.strip_prefix("a:").or_else(|| after.strip_prefix(':'));
        if let Some(token) = token
            && let Some((name, tail)) = token.split_once([':', '<', '>'])
            && token.as_bytes()[name.len()] == b':'
            && !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && let Some((id, end)) = tail.split_once(['>', '<'])
            && tail.as_bytes()[id.len()] == b'>'
            && !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_digit())
        {
            out.push(':');
            out.push_str(name);
            out.push(':');
            rest = end;
        } else {
            out.push('<');
        }
    }
    out.push_str(rest);
    out
}

pub fn plain(spans: &[ChatSpan]) -> String {
    spans
        .iter()
        .map(|span| match span {
            ChatSpan::Text { value } => value.as_str(),
            ChatSpan::Break => "\n",
            ChatSpan::Link { url, .. } => url.as_str(),
        })
        .collect()
}

fn links(line: &str, out: &mut Vec<ChatSpan>) {
    let mut start = 0;
    let mut pos = 0;
    while let Some(index) = line[pos..].find(['h', 'H']) {
        pos += index;
        let rest = &line[pos..];
        if !["http://", "https://"].iter().any(|prefix| {
            rest.get(..prefix.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        }) {
            pos += 1;
            continue;
        }
        let candidate = rest
            .split([' ', '<', '>', '"', '\''])
            .next()
            .unwrap_or_default();
        let mut url = candidate.trim_end_matches(['.', ',', '!', '?', ':', ';', ')', ']', '}']);
        if url.contains("://[")
            && !url.contains(']')
            && let Some(end) = candidate
                .strip_prefix(url)
                .and_then(|tail| tail.strip_prefix(']'))
        {
            url = &candidate[..candidate.len() - end.len()];
        }
        if let Some(label) = link_label(url) {
            push_text(&line[start..pos], out);
            out.push(ChatSpan::Link {
                label,
                url: url.to_owned(),
            });
            start = pos + url.len();
        }
        pos += candidate.len();
    }
    push_text(&line[start..], out);
}

fn push_text(value: &str, out: &mut Vec<ChatSpan>) {
    if !value.is_empty() {
        let value = value
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect::<String>();
        if !value.is_empty() {
            out.push(ChatSpan::Text { value });
        }
    }
}

pub fn link_label(url: &str) -> Option<String> {
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = hostname(url)?;
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let path = &rest[authority.len()..];
    let mut label = host.to_owned();
    if !path.is_empty() && path != "/" {
        label.push_str("/…");
    }
    if label.chars().count() > 32 {
        label = label.chars().take(31).collect();
        label.push('…');
    }
    Some(label)
}

#[cfg(feature = "desktop")]
fn hostname(url: &str) -> Option<String> {
    Some(tauri::Url::parse(url).ok()?.host_str()?.to_owned())
}

#[cfg(not(feature = "desktop"))]
fn hostname(url: &str) -> Option<String> {
    use tokio_tungstenite::tungstenite::http::Uri;
    let uri = url.parse::<Uri>().ok()?;
    let host = uri.host()?;
    let port = uri.authority()?.as_str().strip_prefix(host)?;
    if host.is_empty() || host.contains('%') || (!port.is_empty() && uri.port_u16().is_none()) {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inert_and_decoded_once() {
        let body = spans(
            "<B>A &amp; B</b><br>&lt;i&gt;<SVG><template>x</template></svg><script>'<object>'</script>\r\n<a href='https://bad.test'>ok</a><a:wave:12><:yes:3>",
        );
        assert_eq!(plain(&body), "A & B\n<i>\nok:wave::yes:");
        assert!(!body.iter().any(|s| matches!(s, ChatSpan::Link { .. })));
        assert_eq!(color(Some("#abcDEF")), Some(Rgb(0xabcdef)));
        assert_eq!(color(Some("red")), None);
    }
    #[test]
    fn only_valid_visible_urls() {
        let body =
            spans("https://www.example.test/a?x=1&amp;b=2. https://x@y.test https://a&#9;b.test");
        assert!(
            matches!(&body[0],ChatSpan::Link{url,label} if url=="https://www.example.test/a?x=1&b=2" && label=="example.test/…")
        );
        assert_eq!(body.len(), 2);
        assert!(plain(&body).contains("2. "));
        for url in ["javascript:x", "https:///a", "http://@host", "http://a\0b"] {
            assert!(link_label(url).is_none());
        }
    }
}
