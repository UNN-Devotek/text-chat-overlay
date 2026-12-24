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

fn directional(c: char) -> bool {
    matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200e}'|'\u{200f}'|'\u{061c}')
}

pub fn display_text(mut value: String) -> String {
    value.retain(|c| !directional(c));
    value
}

/// The relay can send markup for the font of the Text Chat mod, which draws `¬` as a star.
pub fn tag(value: Option<String>) -> Option<String> {
    value
        .map(|tag| display_text(without_markup(&tag)).replace('¬', "★"))
        .filter(|s| !s.trim().is_empty())
}

fn without_markup(html: &str) -> String {
    let input = BufferQueue::default();
    input.push_back(html.into());
    let tokenizer = Tokenizer::new(Sink::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner().text
}

pub fn spans(message: &str) -> Vec<ChatSpan> {
    let text = without_markup(&discord(message));
    let mut result = Vec::new();
    for (i, line) in text.replace("\r\n", "\n").split(['\n', '\r']).enumerate() {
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
            .filter(|c| !directional(*c) && (!c.is_control() || *c == '\t'))
            .collect::<String>();
        if !value.is_empty() {
            out.push(ChatSpan::Text { value });
        }
    }
}

pub fn web_url(input: &str) -> Option<url::Url> {
    if input
        .chars()
        .any(|c| directional(c) || c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let (scheme, rest) = input.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains(['@', '%']) {
        return None;
    }
    let parsed = url::Url::parse(input).ok()?;
    (parsed.has_host() && parsed.username().is_empty() && parsed.password().is_none())
        .then_some(parsed)
}

pub fn link_label(url: &str) -> Option<String> {
    let parsed = web_url(url)?;
    let host = parsed.host_str()?;
    let host = host
        .strip_prefix("www.")
        .filter(|s| !s.is_empty())
        .unwrap_or(host);
    let mut label = host.to_owned();
    if parsed.path() != "/" || parsed.query().is_some() || parsed.fragment().is_some() {
        label.push_str("/…");
    }
    if label.chars().count() > 32 {
        label = label.chars().take(31).collect();
        label.push('…');
    }
    Some(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flair_loses_its_markup_and_shows_the_star_of_the_mod() {
        for (sent, shown) in [
            (
                "<font color='#ADFF2F' face='$TextChatFont'>¬</font>",
                Some("★"),
            ),
            ("¬", Some("★")),
            ("[VIP] <3", Some("[VIP] <3")),
            ("<b> </b>", None),
        ] {
            assert_eq!(tag(Some(sent.into())).as_deref(), shown);
        }
    }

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

    #[test]
    fn references_controls_and_url_labels() {
        assert_eq!(plain(&spans("a&#13;&#10;b&#13;c")), "a\nb\nc");
        assert_eq!(link_label("https://www./a").as_deref(), Some("www./…"));
        assert_eq!(link_label("https://www.").as_deref(), Some("www."));
        assert_eq!(
            link_label("https://host.test#anchor").as_deref(),
            Some("host.test/…")
        );
        assert!(
            matches!(&spans("https://host.test/café#part")[0],ChatSpan::Link{url,..} if url.ends_with("café#part"))
        );
        for c in "\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{200e}\u{200f}\u{061c}".chars(){
            let url=format!("https://host.test/{c}x");
            assert!(web_url(&url).is_none());
            assert!(matches!(spans(&url).as_slice(),[ChatSpan::Text{value}] if value=="https://host.test/x"));
        }
    }
}
