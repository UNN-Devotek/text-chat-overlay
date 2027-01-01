//! Switches the bridge mode of the Text Chat mod, which then writes the bridge file.

use std::{
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use crate::{
    ipc::types::{BridgeMode, BridgeModeOp},
    storage::{
        files::{FileError, Staged, read_bounded, remove_stale},
        installations::entries_ignoring_case,
    },
};

const KEY: &str = "bridgeMode";
const LOADER_LIST_NAME: &str = "hudmodloader.ini";
/// The bridge mod of early test builds. Only one mod may write the bridge file.
const OLD_MOD_NAME: &str = "TextChatServerBridge";
const MAX_TEXT: usize = 1 << 20;
const MAX_ATTEMPTS: usize = 3;
/// Longer than the mod needs to save its settings.
const SETTLE: Duration = Duration::from_millis(250);

pub fn run(op: BridgeModeOp, game: &Path) -> Result<BridgeMode, FileError> {
    let Some(target) = Target::find(game) else {
        return Ok(BridgeMode::NeedsMod);
    };
    if target.status()? == BridgeMode::NeedsMod {
        return Ok(BridgeMode::NeedsMod);
    }
    match op {
        BridgeModeOp::Check => {}
        BridgeModeOp::TurnOn => {
            if let Some(list) = &target.loader_list {
                rewrite(list, without_old_mod)?;
            }
            rewrite(&target.settings, |text| with_mode(text, true))?;
        }
        BridgeModeOp::TurnOff => rewrite(&target.settings, |text| with_mode(text, false))?,
    }
    target.status()
}

struct Target {
    settings: PathBuf,
    loader_list: Option<PathBuf>,
}

impl Target {
    /// `None` unless the Text Chat mod is installed and has run once.
    fn find(game: &Path) -> Option<Self> {
        entries_ignoring_case(game, "Data").iter().find_map(|data| {
            find_file(data, "ChatMod.ba2")?;
            let settings = entries_ignoring_case(data, "configuration")
                .iter()
                .find_map(|folder| find_file(folder, "chatmod.ini"))?;
            let loader_list = find_file(data, LOADER_LIST_NAME);
            Some(Self {
                settings,
                loader_list,
            })
        })
    }

    /// Versions with a bridge mode write the key when the game starts.
    fn status(&self) -> Result<BridgeMode, FileError> {
        let text = read_text(&self.settings)?;
        let value = head(&text).find_map(|line| mode(line).map(|(_, value)| value));
        Ok(match value {
            None => BridgeMode::NeedsMod,
            Some(value) if value.eq_ignore_ascii_case("true") => BridgeMode::On,
            Some(_) => BridgeMode::Off,
        })
    }
}

fn find_file(folder: &Path, name: &str) -> Option<PathBuf> {
    entries_ignoring_case(folder, name)
        .into_iter()
        .find(|path| path.is_file())
}

/// One character per byte, because the files have no fixed encoding.
fn read_text(path: &Path) -> Result<String, FileError> {
    let bytes = read_bounded(path, MAX_TEXT)?;
    Ok(bytes.into_iter().map(char::from).collect())
}

fn rewrite(path: &Path, edit: impl Fn(&str) -> String) -> Result<(), FileError> {
    rewrite_settled(path, edit, || thread::sleep(SETTLE))
}

/// The game can save the same file at any time. Its version wins, and the edit starts again from it.
fn rewrite_settled(
    path: &Path,
    edit: impl Fn(&str) -> String,
    pause: impl Fn(),
) -> Result<(), FileError> {
    for _ in 0..MAX_ATTEMPTS {
        match rewrite_unchanged(path, &edit, &pause) {
            Err(FileError::Changed) => {}
            result => return result,
        }
    }
    Err(FileError::Changed)
}

/// Fails with `Changed` if the file is not the same after the pause.
fn rewrite_unchanged(
    path: &Path,
    edit: impl Fn(&str) -> String,
    pause: impl Fn(),
) -> Result<(), FileError> {
    let text = read_text(path)?;
    let edited = edit(&text);
    if edited == text {
        return Ok(());
    }
    if let Err(error) = remove_stale(path) {
        log::warn!(error:?; "old copies not removed");
    }
    pause();
    let bytes: Vec<u8> = edited.chars().map(|character| character as u8).collect();
    Staged::write(path, &bytes)?.commit(|| match read_text(path)? == text {
        true => Ok(()),
        false => Err(FileError::Changed),
    })
}

/// The lines before the first section.
fn head(settings: &str) -> impl Iterator<Item = &str> {
    settings
        .split_inclusive('\n')
        .take_while(|line| !line.trim_start().starts_with('['))
}

/// The text before `=` and the value.
fn mode(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once('=')?;
    let is_mode = key.trim().eq_ignore_ascii_case(KEY);
    is_mode.then(|| (key, value.trim()))
}

fn with_mode(settings: &str, is_on: bool) -> String {
    let length = head(settings).map(str::len).sum();
    let edited: String = head(settings)
        .map(|line| match mode(line) {
            Some((key, _)) => format!("{key}= {is_on}{}", &line[line.trim_end().len()..]),
            None => line.to_owned(),
        })
        .collect();
    edited + &settings[length..]
}

fn without_old_mod(loader_list: &str) -> String {
    loader_list
        .split_inclusive('\n')
        .filter(|line| !line.trim().eq_ignore_ascii_case(OLD_MOD_NAME))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::files::testing::TestDir;
    use std::fs;

    const SETTINGS: &str = "game/Data/Configuration/chatmod.ini";
    const REST: &str = "[fontSettings]\nbridgeMode = false\nfont = \u{e9}\n";

    fn game(head: &str) -> TestDir {
        let dir = TestDir::new();
        dir.write("game/Data/ChatMod.ba2", "");
        dir.write(
            "game/Data/hudmodloader.ini",
            "ImprovedBars\r\ntextchatserverbridge\r\nOther",
        );
        let path = dir.write(SETTINGS, "");
        fs::write(path, latin1(&format!("{head}{REST}"))).unwrap();
        dir
    }

    fn latin1(text: &str) -> Vec<u8> {
        text.chars().map(|character| character as u8).collect()
    }

    fn switch(dir: &TestDir, op: BridgeModeOp) -> Result<BridgeMode, FileError> {
        run(op, &dir.0.join("game"))
    }

    fn read(dir: &TestDir, relative: &str) -> Vec<u8> {
        fs::read(dir.0.join(relative)).unwrap()
    }

    #[test]
    fn switches_only_its_own_line_and_ends_the_old_mod() {
        let dir = game("; note\r\nbridgeMode = false\r\n");
        assert_eq!(switch(&dir, BridgeModeOp::Check), Ok(BridgeMode::Off));
        for _ in 0..2 {
            assert_eq!(switch(&dir, BridgeModeOp::TurnOn), Ok(BridgeMode::On));
            let expected = format!("; note\r\nbridgeMode = true\r\n{REST}");
            assert_eq!(read(&dir, SETTINGS), latin1(&expected));
            assert_eq!(
                read(&dir, "game/Data/hudmodloader.ini"),
                b"ImprovedBars\r\nOther"
            );
        }
        assert_eq!(switch(&dir, BridgeModeOp::TurnOff), Ok(BridgeMode::Off));
        let expected = format!("; note\r\nbridgeMode = false\r\n{REST}");
        assert_eq!(read(&dir, SETTINGS), latin1(&expected));
    }

    #[test]
    fn a_missing_or_older_mod_is_needed_and_stays_unchanged() {
        let older = game("");
        assert_eq!(
            switch(&older, BridgeModeOp::TurnOn),
            Ok(BridgeMode::NeedsMod)
        );
        assert_eq!(read(&older, SETTINGS), latin1(REST));
        assert!(
            read(&older, "game/Data/hudmodloader.ini")
                .windows(20)
                .any(|name| name == b"textchatserverbridge")
        );

        for file in ["game/Data/ChatMod.ba2", SETTINGS] {
            let dir = game("bridgeMode=TRUE\n");
            assert_eq!(switch(&dir, BridgeModeOp::Check), Ok(BridgeMode::On));
            fs::remove_file(dir.0.join(file)).unwrap();
            assert_eq!(
                switch(&dir, BridgeModeOp::TurnOff),
                Ok(BridgeMode::NeedsMod)
            );
        }
    }

    #[test]
    fn a_save_of_the_game_during_the_change_is_kept() {
        let dir = game("bridgeMode = false\n");
        let path = dir.0.join(SETTINGS);
        let saves = std::cell::Cell::new(0);
        let save = |limit| {
            if saves.get() < limit {
                saves.set(saves.get() + 1);
                let saved = format!("bridgeMode = false\n[chat]\nsave = {}\n", saves.get());
                fs::write(&path, saved).unwrap();
            }
        };
        fs::write(&path, "bridgeMode = false\n[ch").unwrap();
        rewrite_settled(&path, |text| with_mode(text, true), || save(1)).unwrap();
        assert_eq!(
            read(&dir, SETTINGS),
            b"bridgeMode = true\n[chat]\nsave = 1\n"
        );

        fs::write(&path, "bridgeMode = false\n").unwrap();
        let refused = rewrite_settled(&path, |text| with_mode(text, true), || save(9));
        assert_eq!(refused, Err(FileError::Changed));
        assert_eq!(
            read(&dir, SETTINGS),
            b"bridgeMode = false\n[chat]\nsave = 4\n"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_read_only_file_stops_the_change() {
        use std::os::unix::fs::PermissionsExt;
        let dir = game("bridgeMode = false\n");
        let path = dir.0.join(SETTINGS);
        fs::set_permissions(path, fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(switch(&dir, BridgeModeOp::TurnOn), Err(FileError::ReadOnly));
        assert_eq!(switch(&dir, BridgeModeOp::Check), Ok(BridgeMode::Off));
    }
}
