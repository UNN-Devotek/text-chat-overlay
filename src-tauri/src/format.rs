use crate::{
    ipc::types::{ChatSpan, TextColor, TextStyle},
    settings::model::Rgb,
};
use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, NullCharacterToken, StartTag, Tag, TagToken, Token, TokenSink,
    TokenSinkResult, Tokenizer, states::RawKind,
};
use std::cell::RefCell;

#[derive(Default)]
struct Body {
    hidden: Vec<String>,
    text: String,
    open: OpenStyles,
    /// Start of each change of style in `text`.
    styles: Vec<(usize, TextStyle)>,
}

impl Body {
    fn push(&mut self, text: &str) {
        let style = self.open.current();
        if self
            .styles
            .last()
            .map_or(TextStyle::default(), |last| last.1)
            != style
        {
            self.styles.push((self.text.len(), style));
        }
        self.text.push_str(text);
    }
}

/// Counts instead of a stack, because markup can close in a different order than it opens.
#[derive(Default)]
struct OpenStyles {
    bold: usize,
    italic: usize,
    underline: usize,
    colors: Vec<Option<TextColor>>,
}

impl OpenStyles {
    fn current(&self) -> TextStyle {
        TextStyle {
            bold: self.bold > 0,
            italic: self.italic > 0,
            underline: self.underline > 0,
            color: self.colors.last().copied().flatten(),
        }
    }

    fn apply(&mut self, tag: &Tag) {
        let opens = tag.kind == StartTag;
        let count = match tag.name.as_ref() {
            "b" => &mut self.bold,
            "i" => &mut self.italic,
            "u" => &mut self.underline,
            "font" if opens => {
                let outer = self.colors.last().copied().flatten();
                self.colors.push(font_color(tag).or(outer));
                return;
            }
            "font" => {
                self.colors.pop();
                return;
            }
            _ => return,
        };
        *count = if opens {
            *count + 1
        } else {
            count.saturating_sub(1)
        };
    }
}

fn font_color(tag: &Tag) -> Option<TextColor> {
    let value = tag.attrs.iter().find(|a| &*a.name.local == "color")?;
    let value = value.value.trim();
    if value.strip_prefix('#').unwrap_or(value) == "[[MENTION_COLOR]]" {
        return Some(TextColor::Mention);
    }
    color(Some(value)).map(TextColor::Rgb)
}

#[derive(Default)]
struct Sink(RefCell<Body>);

impl TokenSink for Sink {
    type Handle = ();
    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut body = self.0.borrow_mut();
        match token {
            CharacterTokens(text) if body.hidden.is_empty() => body.push(&text),
            NullCharacterToken if body.hidden.is_empty() => body.push("\0"),
            TagToken(tag) => {
                let name = tag.name.as_ref();
                if tag.kind != StartTag && !body.hidden.is_empty() {
                    if body.hidden.last().is_some_and(|last| last == name) {
                        body.hidden.pop();
                    }
                } else if tag.kind == StartTag
                    && matches!(
                        name,
                        "script" | "style" | "template" | "iframe" | "object" | "svg" | "math"
                    )
                {
                    if !tag.self_closing || !matches!(name, "svg" | "math") {
                        body.hidden.push(name.to_owned());
                    }
                    match name {
                        "script" => return TokenSinkResult::RawData(RawKind::ScriptData),
                        "style" | "iframe" => return TokenSinkResult::RawData(RawKind::Rawtext),
                        _ => {}
                    }
                } else if body.hidden.is_empty() {
                    if tag.kind == StartTag && name == "br" {
                        body.push("\n");
                    }
                    body.open.apply(&tag);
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
    value.retain(|c| !directional(c) && !c.is_control());
    value
}

pub fn tag(value: Option<String>) -> Option<String> {
    let text = display_text(parse(&value?).text);
    (!text.trim().is_empty()).then_some(text)
}

fn parse(html: &str) -> Body {
    let input = BufferQueue::default();
    input.push_back(html.into());
    let tokenizer = Tokenizer::new(Sink::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner()
}

pub fn spans(message: &str) -> Vec<ChatSpan> {
    let body = parse(&discord(message));
    let mut out = Spans {
        styles: &body.styles,
        result: Vec::new(),
    };
    let mut start = 0;
    let mut after_return = false;
    for line in body.text.split_inclusive(['\n', '\r']) {
        if !(after_return && line == "\n") {
            let content = line.strip_suffix(['\n', '\r']);
            links(start, content.unwrap_or(line), &mut out);
            if content.is_some() {
                out.result.push(ChatSpan::Break);
            }
        }
        after_return = line.ends_with('\r');
        start += line.len();
    }
    out.result
}

struct Spans<'a> {
    styles: &'a [(usize, TextStyle)],
    result: Vec<ChatSpan>,
}

impl Spans<'_> {
    /// `start` is the offset of `text` in the parsed body.
    fn push_text(&mut self, mut start: usize, mut text: &str) {
        while !text.is_empty() {
            let next = self.styles.partition_point(|(from, _)| *from <= start);
            let end = self
                .styles
                .get(next)
                .map_or(text.len(), |(from, _)| text.len().min(from - start));
            let (value, rest) = text.split_at(end);
            let value: String = value
                .chars()
                .filter(|c| !directional(*c) && (!c.is_control() || *c == '\t'))
                .collect();
            if !value.is_empty() {
                let style = next.checked_sub(1).map(|i| self.styles[i].1);
                self.result.push(ChatSpan::Text {
                    value,
                    style: style.filter(|style| *style != TextStyle::default()),
                });
            }
            start += end;
            text = rest;
        }
    }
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
            ChatSpan::Text { value, .. } => value.as_str(),
            ChatSpan::Break => "\n",
            ChatSpan::Link { url, .. } => url.as_str(),
        })
        .collect()
}

/// `offset` is the offset of `line` in the parsed body.
fn links(offset: usize, line: &str, out: &mut Spans) {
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
            out.push_text(offset + start, &line[start..pos]);
            out.result.push(ChatSpan::Link {
                label,
                url: url.to_owned(),
            });
            start = pos + url.len();
        }
        pos += candidate.len();
    }
    out.push_text(offset + start, &line[start..]);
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
    let rest = if parsed.path() != "/" || parsed.query().is_some() || parsed.fragment().is_some() {
        "/…"
    } else {
        ""
    };
    let length = host.chars().count();
    let room = 32 - rest.chars().count();
    // The end of a host names its owner, so a long one loses its start.
    let host = if length > room {
        let end: String = host.chars().skip(length - (room - 1)).collect();
        format!("…{end}")
    } else {
        host.to_owned()
    };
    Some(host + rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flair_keeps_literal_text_without_markup_or_controls() {
        for (sent, shown) in [
            (
                "<font color='#ADFF2F' face='$TextChatFont'>¬</font>",
                Some("¬"),
            ),
            ("¬", Some("¬")),
            ("[MOD]", Some("[MOD]")),
            ("[VIP] <3", Some("[VIP] <3")),
            ("a\0\t<br>\u{202e}¬", Some("a¬")),
            ("<b> \u{200f}\u{7f}</b>", None),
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
    fn only_the_fixed_set_of_markup_styles_text() {
        let styled = |value: &str, change: fn(&mut TextStyle)| {
            let mut style = TextStyle::default();
            change(&mut style);
            ChatSpan::Text {
                value: value.into(),
                style: Some(style),
            }
        };
        let plain = |value: &str| ChatSpan::Text {
            value: value.into(),
            style: None,
        };
        let link = || ChatSpan::Link {
            label: "host.test".into(),
            url: "https://host.test".into(),
        };
        for (sent, shown) in [
            (
                "a <b>b <i>c</b> d</i> <u>e</u>",
                vec![
                    plain("a "),
                    styled("b ", |s| s.bold = true),
                    styled("c", |s| (s.bold, s.italic) = (true, true)),
                    styled(" d", |s| s.italic = true),
                    plain(" "),
                    styled("e", |s| s.underline = true),
                ],
            ),
            (
                "<font color='#ff0000'>a<font size='90'>b</font>\r\n<font color=\"#[[MENTION_COLOR]]\" class=\"mention\">@c</font></font>d",
                vec![
                    styled("ab", |s| s.color = Some(TextColor::Rgb(Rgb(0xff0000)))),
                    ChatSpan::Break,
                    styled("@c", |s| s.color = Some(TextColor::Mention)),
                    plain("d"),
                ],
            ),
            (
                "<b>a https://host.test b</b>",
                vec![
                    styled("a ", |s| s.bold = true),
                    link(),
                    styled(" b", |s| s.bold = true),
                ],
            ),
            ("https://<b>host.test</b>", vec![link()]),
            (
                "</b></font>a<font color='red' style='color:red'>b</font><strong>c</strong><svg><b></svg>d",
                vec![plain("abcd")],
            ),
        ] {
            assert_eq!(spans(sent), shown, "{sent}");
        }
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
        assert_eq!(
            link_label("https://www.nexusmods.com.fallout76-mods-151.example.net/a").as_deref(),
            Some("…allout76-mods-151.example.net/…")
        );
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
            assert!(matches!(spans(&url).as_slice(),[ChatSpan::Text{value,..}] if value=="https://host.test/x"));
        }
        assert_eq!(display_text("Pe\0\n\u{202e}er".into()), "Peer");
    }
}
