//! Puts the bridge mod that this build carries into the game, and removes it.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::paths::PROTON_USER;
use crate::{
    ipc::types::{BridgeMod, BridgeModOp},
    storage::{
        files::{FileError, read_bounded, replace},
        installations::{Installation, entries_ignoring_case},
    },
};

/// Empty in a build without `TCO_BRIDGE_ARCHIVE`.
const ARCHIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bridge.ba2"));
const ARCHIVE_NAME: &str = "TextChatServerBridge.ba2";
const MOD_NAME: &str = "TextChatServerBridge";
const LOADER_ARCHIVE_NAME: &str = "HUDModLoader.ba2";
const LOADER_LIST_NAME: &str = "hudmodloader.ini";
const MAX_TEXT: usize = 1 << 20;

/// `documents` is the Documents folder on Windows. Under Proton the library of the game leads to it.
pub fn run(
    op: BridgeModOp,
    game: &Installation,
    documents: Option<&Path>,
) -> Result<BridgeMod, FileError> {
    apply(ARCHIVE, op, game, documents)
}

fn apply(
    archive: &[u8],
    op: BridgeModOp,
    game: &Installation,
    documents: Option<&Path>,
) -> Result<BridgeMod, FileError> {
    if archive.is_empty() {
        return Ok(BridgeMod::Unavailable);
    }
    let Some(target) = Target::find(game, documents)? else {
        return Ok(BridgeMod::NeedsLoader);
    };
    match op {
        BridgeModOp::Check => {}
        BridgeModOp::Install => target.install(archive)?,
        BridgeModOp::Remove => target.remove()?,
    }
    target.status(archive)
}

struct Target {
    archive: PathBuf,
    loader_list: PathBuf,
    game_settings: PathBuf,
}

impl Target {
    /// `None` unless HUDModLoader is installed and the game loads it.
    fn find(game: &Installation, documents: Option<&Path>) -> Result<Option<Self>, FileError> {
        let Some(game_settings) = game_settings(game, documents) else {
            return Ok(None);
        };
        let loads_mods = read_text(&game_settings)?
            .lines()
            .filter_map(parse_list)
            .any(|(_, archives, _)| position(&archives, LOADER_ARCHIVE_NAME).is_some());
        let target = entries_ignoring_case(&game.root, "Data")
            .iter()
            .filter(|data| loads_mods && find_file(data, LOADER_ARCHIVE_NAME).is_some())
            .find_map(|data| {
                Some(Self {
                    archive: find_file(data, ARCHIVE_NAME)
                        .unwrap_or_else(|| data.join(ARCHIVE_NAME)),
                    loader_list: find_file(data, LOADER_LIST_NAME)?,
                    game_settings: game_settings.clone(),
                })
            });
        Ok(target)
    }

    fn status(&self, archive: &[u8]) -> Result<BridgeMod, FileError> {
        let is_current = match read_bounded(&self.archive, archive.len()) {
            Err(FileError::Missing) => return Ok(BridgeMod::Absent),
            Err(FileError::TooLarge) => false,
            read => read? == archive,
        };
        let loader_list = read_text(&self.loader_list)?;
        let game_settings = read_text(&self.game_settings)?;
        let is_listed =
            with_mod(&loader_list) == loader_list && with_archive(&game_settings) == game_settings;
        Ok(match is_current && is_listed {
            true => BridgeMod::Installed,
            false => BridgeMod::Outdated,
        })
    }

    fn install(&self, archive: &[u8]) -> Result<(), FileError> {
        replace(&self.archive, archive)?;
        rewrite(&self.loader_list, with_mod)?;
        rewrite(&self.game_settings, with_archive)
    }

    fn remove(&self) -> Result<(), FileError> {
        rewrite(&self.game_settings, without_archive)?;
        rewrite(&self.loader_list, without_mod)?;
        match fs::remove_file(&self.archive) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}

fn game_settings(game: &Installation, documents: Option<&Path>) -> Option<PathBuf> {
    let name = match game.root.join("Project76_GamePass.exe").is_file() {
        true => "Project76Custom.ini",
        false => "Fallout76Custom.ini",
    };
    let proton = game.library.iter().flat_map(|library| {
        ["Documents", "My Documents"].map(|folder| library.join(PROTON_USER).join(folder))
    });
    documents
        .map(Path::to_owned)
        .into_iter()
        .chain(proton)
        .find_map(|documents| find_file(&documents.join("My Games/Fallout 76"), name))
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

fn rewrite(path: &Path, edit: fn(&str) -> String) -> Result<(), FileError> {
    let text = read_text(path)?;
    let edited = edit(&text);
    if edited == text {
        return Ok(());
    }
    let bytes: Vec<u8> = edited.chars().map(|character| character as u8).collect();
    replace(path, &bytes)
}

fn with_mod(loader_list: &str) -> String {
    if loader_list.lines().any(is_mod) {
        return loader_list.to_owned();
    }
    let end = match loader_list.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    };
    let gap = match loader_list.is_empty() || loader_list.ends_with('\n') {
        true => "",
        false => end,
    };
    format!("{loader_list}{gap}{MOD_NAME}{end}")
}

fn without_mod(loader_list: &str) -> String {
    loader_list
        .split_inclusive('\n')
        .filter(|line| !is_mod(line))
        .collect()
}

fn is_mod(line: &str) -> bool {
    line.trim().eq_ignore_ascii_case(MOD_NAME)
}

/// The Text Chat mod must stay last, so the entry follows the loader.
fn with_archive(game_settings: &str) -> String {
    edit_lists(game_settings, |archives| {
        if position(archives, ARCHIVE_NAME).is_none()
            && let Some(loader) = position(archives, LOADER_ARCHIVE_NAME)
        {
            archives.insert(loader + 1, ARCHIVE_NAME);
        }
    })
}

fn without_archive(game_settings: &str) -> String {
    edit_lists(game_settings, |archives| {
        archives.retain(|archive| !is_archive(archive, ARCHIVE_NAME));
    })
}

fn edit_lists(game_settings: &str, edit: impl Fn(&mut Vec<&str>)) -> String {
    let edit_line = |line| match parse_list(line) {
        Some((key, mut archives, end)) => {
            edit(&mut archives);
            format!("{key}={}{end}", archives.join(","))
        }
        None => line.to_owned(),
    };
    game_settings.split_inclusive('\n').map(edit_line).collect()
}

/// The key, the entries and the line end of `key=a,b`.
fn parse_list(line: &str) -> Option<(&str, Vec<&str>, &str)> {
    let (text, end) = line.split_at(line.trim_end().len());
    let (key, value) = text.split_once('=')?;
    (!key.trim_start().starts_with(';')).then(|| (key, value.split(',').collect(), end))
}

fn position(archives: &[&str], name: &str) -> Option<usize> {
    archives
        .iter()
        .position(|archive| is_archive(archive, name))
}

fn is_archive(entry: &str, name: &str) -> bool {
    entry.trim().eq_ignore_ascii_case(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::files::testing::TestDir;

    const SETTINGS: &str = "[Archive]\r\n;sResourceArchive2List=HUDModLoader.ba2\r\n\
        sResourceIndexFileList=a.ba2\r\nsResourceArchive2List = HUDModLoader.ba2, b\u{e9}.ba2,ChatMod.ba2\r\n";
    const MODS: &str = "ImprovedBars\r\nFCMServerBridge";
    const SETTINGS_FILE: &str = "docs/My Games/Fallout 76/Fallout76Custom.ini";

    struct Game(TestDir, Installation);

    impl Game {
        fn new() -> Self {
            let dir = TestDir::new();
            dir.write("game/Fallout76.exe", "");
            dir.write("game/Data/HUDModLoader.ba2", "");
            dir.write("game/Data/hudmodloader.ini", MODS);
            let game = Installation {
                root: dir.0.join("game"),
                library: None,
                running: false,
            };
            let game = Self(dir, game);
            game.set_settings(SETTINGS);
            game
        }

        fn set_settings(&self, text: &str) {
            let path = self.0.write(SETTINGS_FILE, "");
            fs::write(path, latin1(text)).unwrap();
        }

        fn run(&self, op: BridgeModOp) -> Result<BridgeMod, FileError> {
            apply(b"mod 1", op, &self.1, Some(&self.0.0.join("docs")))
        }

        fn read(&self, relative: &str) -> Vec<u8> {
            fs::read(self.0.0.join(relative)).unwrap()
        }
    }

    fn latin1(text: &str) -> Vec<u8> {
        text.chars().map(|character| character as u8).collect()
    }

    #[test]
    fn installs_once_beside_other_mods_and_removes_only_itself() {
        let game = Game::new();
        assert_eq!(game.run(BridgeModOp::Check), Ok(BridgeMod::Absent));
        for _ in 0..2 {
            assert_eq!(game.run(BridgeModOp::Install), Ok(BridgeMod::Installed));
            assert_eq!(game.read("game/Data/TextChatServerBridge.ba2"), b"mod 1");
            assert_eq!(
                game.read("game/Data/hudmodloader.ini"),
                b"ImprovedBars\r\nFCMServerBridge\r\nTextChatServerBridge\r\n"
            );
            let expected = SETTINGS.replace(
                "= HUDModLoader.ba2,",
                "= HUDModLoader.ba2,TextChatServerBridge.ba2,",
            );
            assert_eq!(game.read(SETTINGS_FILE), latin1(&expected));
        }

        assert_eq!(game.run(BridgeModOp::Remove), Ok(BridgeMod::Absent));
        assert_eq!(game.read(SETTINGS_FILE), latin1(SETTINGS));
        assert_eq!(
            game.read("game/Data/hudmodloader.ini"),
            format!("{MODS}\r\n").as_bytes()
        );
    }

    #[test]
    fn another_version_or_a_lost_entry_is_outdated() {
        let game = Game::new();
        for (file, text) in [
            ("game/Data/TextChatServerBridge.ba2", "mod 2"),
            ("game/Data/TextChatServerBridge.ba2", "a longer mod"),
            ("game/Data/hudmodloader.ini", MODS),
            (SETTINGS_FILE, "sResourceArchive2List=HUDModLoader.ba2"),
        ] {
            assert_eq!(game.run(BridgeModOp::Install), Ok(BridgeMod::Installed));
            game.0.write(file, text);
            assert_eq!(game.run(BridgeModOp::Check), Ok(BridgeMod::Outdated));
        }
        assert_eq!(game.run(BridgeModOp::Install), Ok(BridgeMod::Installed));
    }

    #[test]
    fn writes_nothing_without_a_loader() {
        let game = Game::new();
        game.set_settings("[Archive]\n;sResourceArchive2List=HUDModLoader.ba2\n");
        assert_eq!(game.run(BridgeModOp::Install), Ok(BridgeMod::NeedsLoader));

        for file in ["HUDModLoader.ba2", "hudmodloader.ini"] {
            let game = Game::new();
            let data = game.1.root.join("Data");
            fs::remove_file(data.join(file)).unwrap();
            assert_eq!(game.run(BridgeModOp::Install), Ok(BridgeMod::NeedsLoader));
            assert!(!data.join(ARCHIVE_NAME).exists());
        }
        assert_eq!(
            apply(b"", BridgeModOp::Install, &game.1, None),
            Ok(BridgeMod::Unavailable)
        );
    }

    #[test]
    fn finds_the_settings_of_each_edition() {
        let mut game = Game::new();
        let proton = format!("library/{PROTON_USER}/My Documents/My Games/Fallout 76");
        let steam = game.0.write(&format!("{proton}/Fallout76Custom.ini"), "");
        let xbox = game.0.write(&format!("{proton}/Project76Custom.ini"), "");
        game.1.library = Some(game.0.0.join("library"));
        assert_eq!(game_settings(&game.1, None), Some(steam));
        game.0.write("game/Project76_GamePass.exe", "");
        assert_eq!(game_settings(&game.1, None), Some(xbox));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_read_only_list_stops_the_installation() {
        use std::os::unix::fs::PermissionsExt;
        let game = Game::new();
        let list = game.1.root.join("Data").join(LOADER_LIST_NAME);
        fs::set_permissions(&list, fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(game.run(BridgeModOp::Install), Err(FileError::ReadOnly));
        assert_eq!(game.run(BridgeModOp::Check), Ok(BridgeMod::Outdated));
    }
}
