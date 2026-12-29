use super::*;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Catalog {
    commands: Vec<Command>,
    events: BTreeMap<String, String>,
    pages: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Command {
    names: Vec<String>,
    #[serde(flatten)]
    action: Action,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Action {
    Help,
    Keybinds,
    Hide,
    Channel { channel: Channel },
    Whisper,
    Reply,
    Lookup { target: String },
}
static CATALOG: LazyLock<Result<Catalog, serde_json::Error>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../src/shared/commands.json")));

pub fn page(target: &Target) -> Option<String> {
    let pages = &CATALOG.as_ref().ok()?.pages;
    let mut suffix = String::new();
    let name = match target {
        Target::Wiki { term: Some(term) } if !term.trim().is_empty() => {
            let term = term.trim();
            if matches!(term, "." | "..") || term.chars().any(char::is_control) {
                return None;
            }

            for b in term.bytes() {
                if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                    suffix.push(b as char);
                } else {
                    suffix.push_str(&format!("%{b:02X}"));
                }
            }
            "wikiSearch"
        }
        Target::Wiki { .. } => "wiki",
        Target::Camp => "camp",
        Target::NukeCodes => "nukecodes",
        Target::Minerva => "minerva",
        Target::ServerStatus => "serverstatus",
        Target::HudModLoader => "hudmodloader",
        Target::TextChat => "textchat",
        Target::Register => "register",
        Target::Updates => {
            let id = option_env!("NEXUS_MOD_ID")
                .and_then(|id| id.parse::<u64>().ok())
                .filter(|id| !matches!(id, 0 | 4082))?;
            if !cfg!(feature = "prod") || option_env!("NEXUS_GAME_DOMAIN") != Some("fallout76") {
                return None;
            }
            return Some(format!("https://www.nexusmods.com/fallout76/mods/{id}"));
        }
    };
    let base = pages.get(name)?;
    if !base.starts_with("https://") || !suffix.is_empty() && base.contains(['?', '#']) {
        return None;
    }
    format::web_url(base)?;
    Some(format!("{base}{suffix}"))
}

fn whisper(args: &str) -> Result<(&str, &str), Code> {
    let (name, tail) = if let Some(quoted) = args.strip_prefix('"') {
        quoted.split_once('"').ok_or(Code::Usage)?
    } else {
        let pair = args.split_at(args.find(' ').ok_or(Code::Usage)?);
        if pair.0.contains(char::is_whitespace) {
            return Err(Code::Usage);
        }
        pair
    };
    if name.trim().is_empty()
        || name.contains('"')
        || name.contains(char::is_control)
        || !tail.starts_with(' ')
    {
        return Err(Code::Usage);
    }
    Ok((name, tail.trim_start()))
}

fn lookup(target: &str, args: &str) -> Result<Route, Code> {
    let target = match target {
        "wiki" => Target::Wiki {
            term: (!args.is_empty()).then(|| args.to_owned()),
        },
        _ if !args.is_empty() => return Err(Code::Usage),
        "camp" => Target::Camp,
        "minerva" => Target::Minerva,
        "serverstatus" => Target::ServerStatus,
        "nukecodes" => Target::NukeCodes,
        _ => return Err(Code::Usage),
    };
    Ok(Route::Lookup { target })
}

fn resolve(view: &View, text: &str, last: Option<&str>) -> Result<(Route, String), Code> {
    let (active, recipient) = match view {
        View::Combined => (Channel::Global, None),
        View::Channel { id } if !matches!(id, Channel::Alert | Channel::Dm) => (*id, None),
        View::Whisper { peer } if !peer.trim().is_empty() => (Channel::Dm, Some(peer.clone())),
        _ => return Err(Code::ReadOnly),
    };
    let trimmed = text.trim();
    if !trimmed.starts_with('/') {
        return Ok((
            Route::Message {
                channel: active,
                peer: recipient,
            },
            trimmed.to_owned(),
        ));
    }
    let (verb, args) = trimmed
        .split_once(char::is_whitespace)
        .unwrap_or((trimmed, ""));
    let args = args.trim_start();
    let verb = verb.to_ascii_lowercase();
    let catalog = CATALOG.as_ref().map_err(|_| Code::Invalid)?;
    let action = catalog
        .commands
        .iter()
        .find(|cmd| cmd.names.contains(&verb))
        .map(|cmd| &cmd.action);
    let (channel, peer, body) = match action {
        Some(Action::Lookup { target }) => return Ok((lookup(target, args)?, String::new())),
        Some(Action::Help | Action::Keybinds | Action::Hide) if !args.is_empty() => {
            return Err(Code::Usage);
        }
        Some(Action::Help) => return Ok((Route::Help, String::new())),
        Some(Action::Keybinds) => return Ok((Route::Keybinds, String::new())),
        Some(Action::Hide) => return Ok((Route::Hide, String::new())),
        Some(Action::Channel { channel }) => (*channel, None, args.to_owned()),
        Some(Action::Whisper) => {
            let (peer, body) = whisper(args)?;
            (Channel::Dm, Some(peer.to_owned()), body.to_owned())
        }
        Some(Action::Reply) => (
            Channel::Dm,
            Some(last.ok_or(Code::NoReplyPeer)?.to_owned()),
            args.to_owned(),
        ),
        None => {
            let Some(event) = catalog.events.get(&verb) else {
                return Ok((
                    Route::Command {
                        channel: active,
                        peer: recipient,
                    },
                    trimmed.to_owned(),
                ));
            };
            if !args.is_empty() {
                return Err(Code::Usage);
            }
            (
                Channel::Event,
                None,
                format!("{event} event on this server."),
            )
        }
    };
    if peer
        .as_ref()
        .is_some_and(|p| p.trim().is_empty() || p.contains(char::is_control))
        || body.is_empty()
        || body.starts_with('/')
    {
        return Err(Code::Usage);
    }
    if active == Channel::Dm && peer != recipient {
        return Err(Code::WrongTarget);
    }
    Ok((Route::Message { channel, peer }, body))
}

impl Chat {
    pub(super) fn resolve(&self, view: View, text: String) -> (Draft, String) {
        let (route, body) = resolve(&view, &text, self.last_peer.as_deref())
            .unwrap_or_else(|reason| (Route::Unavailable { reason }, text.clone()));
        let limit = match route {
            Route::Command { channel, .. } | Route::Message { channel, .. } => {
                Some(channel.limit() as u32)
            }
            _ => None,
        };
        let used = body.chars().count() as u32;
        (
            Draft {
                view,
                text,
                route,
                used,
                limit,
            },
            body,
        )
    }
    pub fn draft(&self, view: &View) -> Draft {
        self.resolve(
            view.clone(),
            self.drafts.get(view).cloned().unwrap_or_default(),
        )
        .0
    }
    pub fn drafts(&self) -> Vec<Draft> {
        self.drafts.keys().map(|v| self.draft(v)).collect()
    }
    pub(super) fn set_peer(&mut self, peer: Option<String>, effects: &mut Vec<Effect>) {
        if self.last_peer == peer {
            return;
        }
        let old = self.drafts();
        self.last_peer = peer;
        for prior in old {
            let value = self.draft(&prior.view);
            if value.route != prior.route {
                effects.push(reroute(value));
            }
        }
    }
}
