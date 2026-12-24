use super::model::*;
use crate::{
    ids::Channel,
    ipc::types::{Change, Code, LayoutEdit},
};
use std::collections::BTreeSet;

pub(super) fn step(value: f32, min: f32) -> bool {
    (min..=1.).contains(&value) && (value * 100.).round() / 100. == value
}

pub(super) fn keywords(values: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    values
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
        .collect()
}

pub(super) fn emoji(value: &str) -> bool {
    fn base(c: char) -> bool {
        matches!(c as u32,0x1f000..=0x1faff|0x2600..=0x27bf|0x2300..=0x23ff|0x2194..=0x21ff|0x24c2|0x2b00..=0x2bff|0xa9|0xae|0x203c|0x2049|0x2122|0x2139|0x3030|0x303d|0x3297|0x3299|0x25aa..=0x25ff|0x2934|0x2935)
    }
    let mut chars = value.chars();
    if let (Some(a), Some(b), None) = (chars.next(), chars.next(), chars.next())
        && [a, b]
            .iter()
            .all(|c| (0x1f1e6..=0x1f1ff).contains(&(*c as u32)))
    {
        return true;
    }
    if let Some(key) = value.strip_suffix('\u{20e3}') {
        return matches!(
            key.trim_end_matches('\u{fe0f}').as_bytes(),
            [b'0'..=b'9' | b'#' | b'*']
        );
    }
    value.split('\u{200d}').all(|part| {
        let mut chars = part.chars();
        chars.next().is_some_and(base)
            && chars.all(|c| matches!(c as u32,0xfe0f|0x1f3fb..=0x1f3ff|0xe0020..=0xe007f))
    })
}

pub(super) fn game(c: Channel) -> bool {
    !matches!(c, Channel::Alert | Channel::Clan | Channel::Dm)
}
pub(super) fn tab(c: Channel) -> bool {
    !matches!(c, Channel::Alert | Channel::Dm)
}

pub(super) fn order(list: &mut Vec<Channel>) {
    let mut seen = BTreeSet::new();
    list.retain(|&c| seen.insert(c));
}

fn apply_layout(layout: &mut Layout, mut edit: LayoutEdit) -> Result<(), Code> {
    if edit.hidden.iter().any(|&c| !tab(c))
        || edit.default_key.is_some_and(|c| !tab(c))
        || edit.orders.values().flatten().any(|&c| !game(c))
        || edit.colors.values().any(|rgb| rgb.0 > 0xffffff)
    {
        return Err(Code::Invalid);
    }
    for list in edit.orders.values_mut() {
        order(list)
    }
    if let Some(key) = edit.default_key
        && edit.hidden.contains(&key)
    {
        if layout.default_key == Some(key) {
            edit.default_key = std::iter::once(Channel::Global)
                .chain(edit.orders.values().flatten().copied())
                .chain([
                    Channel::Trade,
                    Channel::Event,
                    Channel::Clan,
                    Channel::Local,
                    Channel::Party,
                    Channel::Server,
                ])
                .find(|c| !edit.hidden.contains(c));
        } else {
            edit.hidden.remove(&key);
        }
    }
    layout.orders = edit.orders;
    layout.hidden = edit.hidden;
    layout.default_key = edit.default_key;
    layout.colors = edit.colors;
    Ok(())
}

pub(super) fn change(s: &mut Settings, change: Change) -> Result<bool, Code> {
    let continuous = matches!(
        change,
        Change::FontSize(_)
            | Change::WindowOpacity(_)
            | Change::TextOpacity(_)
            | Change::ScanlineIntensity(_)
            | Change::NotifySoundVolume(_)
            | Change::IdleCollapseSeconds(_)
            | Change::MentionColor(_)
    );
    let a = &mut s.appearance;
    let n = &mut s.notifications;
    let idle = &mut s.window.idle;
    match change {
        Change::ThemeId(v) => a.theme_id = v,
        Change::FontId(v) => a.font_id = v,
        Change::FontSize(v @ 9..=22) => a.font_size = v,
        Change::WindowOpacity(v) if step(v, 0.) => a.window_opacity = v,
        Change::TextOpacity(v) if step(v, 0.3) => a.text_opacity = v,
        Change::ScanlineIntensity(v) if step(v, 0.) => a.scanline_intensity = v,
        Change::ShowHints(v) => a.show_hints = v,
        Change::ShowUnreadDots(v) => a.show_unread_dots = v,
        Change::ShowTimestamps(v) => a.show_timestamps = v,
        Change::TimestampFormat(v) => a.timestamp_format = v,
        Change::MentionColor(v) => a.mention_color = v,
        Change::NotifyKeywords(v) => n.notify_keywords = keywords(v),
        Change::NotifySoundEnabled(v) => n.notify_sound_enabled = v,
        Change::NotifySoundVolume(v) if step(v, 0.) => n.notify_sound_volume = v,
        Change::FadeWhenIdle(v) => idle.fade_when_idle = v,
        Change::AutoHideMode(v) => idle.auto_hide_mode = v,
        Change::IdleCollapseSeconds(v @ 5..=120) => idle.idle_collapse_seconds = v,
        Change::AlwaysShowServerStats(v) => layout(s)?.always_show_server_stats = v,
        Change::Layout(v) => apply_layout(layout(s)?, v)?,
        _ => return Err(Code::Invalid),
    }
    Ok(continuous)
}

pub(super) fn layout(s: &mut Settings) -> Result<&mut Layout, Code> {
    let id = s
        .setup
        .active_account
        .filter(|_| !s.setup.signed_out)
        .ok_or(Code::Unavailable)?
        .id;
    Ok(s.accounts.entry(id).or_default())
}
