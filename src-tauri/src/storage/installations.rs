use std::{
    fs,
    path::{Component, Path, PathBuf, Prefix},
};

use super::files::read_bounded;
use crate::{config::TOKEN_FILE, platform::GameSample};

#[cfg_attr(target_os = "linux", path = "installations/linux.rs")]
#[cfg_attr(windows, path = "installations/windows.rs")]
mod native;

pub use native::steam_roots;

const APP_ID: &str = "1151340";
const GAME_EXECUTABLES: [&str; 2] = ["Fallout76.exe", "Project76_GamePass.exe"];
const MAX_PROCESSES: usize = 8;
const MAX_LIBRARIES: usize = 16;
const MAX_METADATA: usize = 65_536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    /// Canonical game folder.
    pub root: PathBuf,
    /// Steam library that holds the folder, if any.
    pub library: Option<PathBuf>,
    pub running: bool,
}

/// Start points of the discovery, resolved by the caller so that tests need no real profile.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub chosen: Option<PathBuf>,
    /// The folder of an earlier start. It counts only while it holds the game.
    pub last: Option<PathBuf>,
    pub steam: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenFileError {
    Missing,
    Ambiguous,
    /// A Dev build reached the Prod file through a link.
    WrongChannel,
}

/// The chosen folder comes first. Steam libraries count only while no running game is located.
pub fn discover(game: Option<&GameSample>, roots: &Roots) -> Vec<Installation> {
    let running: Vec<PathBuf> = game
        .into_iter()
        .flat_map(|sample| sample.pids.iter().take(MAX_PROCESSES))
        .filter_map(|pid| canonical_folder(&native::running_folder(*pid)?))
        .collect();
    let mut found: Vec<Installation> = roots
        .chosen
        .iter()
        .filter_map(|root| validate(root))
        .collect();
    found.extend(
        (roots.last.iter())
            .filter_map(|root| canonical_folder(root))
            .filter(|root| has_game(root))
            .map(from_root),
    );
    found.extend(running.iter().cloned().map(from_root));
    if running.is_empty() {
        found.extend(steam_installations(&roots.steam));
    }
    let mut distinct: Vec<Installation> = Vec::new();
    for mut installation in found {
        if distinct.iter().all(|known| known.root != installation.root) {
            installation.running = running.contains(&installation.root);
            distinct.push(installation);
        }
    }
    distinct
}

/// Accepts a local folder with a game executable or with the token file.
pub fn validate(root: &Path) -> Option<Installation> {
    let root = canonical_folder(root)?;
    (has_game(&root) || token_file(&root).is_ok()).then(|| from_root(root))
}

/// The resolved token file of this channel.
pub fn token_file(root: &Path) -> Result<PathBuf, TokenFileError> {
    let mut files: Vec<PathBuf> = data_folders(root, "modsdata")
        .iter()
        .filter_map(|folder| fs::canonicalize(folder.join(TOKEN_FILE)).ok())
        .collect();
    files.sort();
    files.dedup();
    let file = files.pop().ok_or(TokenFileError::Missing)?;
    if !files.is_empty() {
        return Err(TokenFileError::Ambiguous);
    }
    let is_prod_file = file
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("textchat.json"));
    if is_prod_file && !cfg!(feature = "prod") {
        return Err(TokenFileError::WrongChannel);
    }
    Ok(file)
}

/// Canonical folders `Data/<name>`. Linux can hold several spellings.
pub fn data_folders(root: &Path, name: &str) -> Vec<PathBuf> {
    let existing = |folders: Vec<PathBuf>| {
        let mut folders: Vec<PathBuf> = folders
            .iter()
            .filter_map(|path| canonical_folder(path))
            .collect();
        folders.sort();
        folders.dedup();
        folders
    };
    let usual = existing(vec![
        root.join("Data").join(name),
        root.join("data").join(name),
    ]);
    if cfg!(windows) || !usual.is_empty() {
        return usual;
    }
    existing(
        entries_ignoring_case(root, "data")
            .iter()
            .flat_map(|data| entries_ignoring_case(data, name))
            .collect(),
    )
}

pub fn entries_ignoring_case(folder: &Path, name: &str) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().eq_ignore_ascii_case(name))
        .map(|entry| entry.path())
        .collect()
}

fn has_game(folder: &Path) -> bool {
    GAME_EXECUTABLES
        .iter()
        .any(|name| folder.join(name).is_file())
}

fn from_root(root: PathBuf) -> Installation {
    let library = root
        .parent()
        .filter(|common| common.ends_with("common"))
        .and_then(Path::parent)
        .filter(|steamapps| steamapps.ends_with("steamapps"))
        .and_then(Path::parent)
        .map(Path::to_owned);
    Installation {
        root,
        library,
        running: false,
    }
}

/// The roots and the libraries that they list.
pub fn steam_libraries(steam: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = std::collections::BTreeSet::new();
    let roots: Vec<_> = steam
        .iter()
        .filter_map(|root| canonical_folder(root))
        .filter(|root| seen.insert(root.clone()))
        .take(MAX_LIBRARIES)
        .collect();
    let mut libraries = roots.clone();
    for root in roots {
        if libraries.len() == MAX_LIBRARIES {
            break;
        }
        for (key, value) in read_pairs(&root.join("steamapps/libraryfolders.vdf")) {
            if key == "path"
                && let Some(path) = canonical_folder(Path::new(&value))
                && seen.insert(path.clone())
            {
                libraries.push(path);
                if libraries.len() == MAX_LIBRARIES {
                    break;
                }
            }
        }
    }
    libraries
}

fn steam_installations(steam: &[PathBuf]) -> Vec<Installation> {
    steam_libraries(steam)
        .into_iter()
        .filter_map(|library| {
            let steamapps = library.join("steamapps");
            let manifest = read_pairs(&steamapps.join(format!("appmanifest_{APP_ID}.acf")));
            let folder = steamapps.join("common").join(install_folder(&manifest)?);
            let root = canonical_folder(&folder).filter(|root| has_game(root))?;
            Some(Installation {
                root,
                library: Some(library),
                running: false,
            })
        })
        .collect()
}

fn install_folder(manifest: &[(String, String)]) -> Option<&str> {
    let only = |wanted: &str| {
        let mut values = manifest.iter().filter(|(key, _)| key == wanted);
        let (_, value) = values.next()?;
        values.next().is_none().then_some(value.as_str())
    };
    let name = only("installdir")?;
    let is_component = !matches!(name, "" | "." | "..")
        && !name.contains(|c: char| c.is_control() || "/\\:".contains(c));
    (only("appid")? == APP_ID && is_component).then_some(name)
}

fn read_pairs(path: &Path) -> Vec<(String, String)> {
    read_bounded(path, MAX_METADATA)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| parse_pairs(&text))
        .unwrap_or_default()
}

/// Key and value pairs of Valve's text format at every depth.
fn parse_pairs(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut key = None;
    let mut chars = text.chars();
    while let Some(start) = chars.next() {
        match start {
            '{' | '}' => key = None,
            '"' => {
                let Some(value) = quoted(&mut chars) else {
                    break;
                };
                match key.take() {
                    Some(key) => pairs.push((key, value)),
                    None => key = Some(value),
                }
            }
            _ => {}
        }
    }
    pairs
}

/// The rest of a quoted text. Only `\"` and `\\` are escapes.
fn quoted(chars: &mut std::str::Chars) -> Option<String> {
    let mut value = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(value),
            '\\' => match chars.next()? {
                escaped @ ('"' | '\\') => value.push(escaped),
                other => value.extend(['\\', other]),
            },
            other => value.push(other),
        }
    }
}

fn canonical_folder(path: &Path) -> Option<PathBuf> {
    let is_local = |path: &Path| match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        _ => true,
    };
    if !path.is_absolute() || !is_local(path) {
        return None;
    }
    let path = fs::canonicalize(path).ok()?;
    (is_local(&path) && path.is_dir()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::files::testing::TestDir;

    fn manifest(app: &str, folder: &str) -> String {
        format!(r#""AppState" {{ "appid" "{app}" "name" "installdir" "installdir" "{folder}" }}"#)
    }

    fn found(steam: &Path, chosen: Option<PathBuf>) -> Vec<PathBuf> {
        found_after(steam, chosen, None)
    }

    fn found_after(steam: &Path, chosen: Option<PathBuf>, last: Option<PathBuf>) -> Vec<PathBuf> {
        let roots = Roots {
            chosen,
            last,
            steam: vec![steam.to_owned()],
        };
        discover(None, &roots)
            .into_iter()
            .map(|found| found.root)
            .collect()
    }

    #[test]
    fn finds_the_game_in_every_steam_library() {
        let dir = TestDir::new();
        let steam = dir.0.join("steam");
        let other = dir.0.join("other");
        let escaped = other.to_str().unwrap().replace('\\', r"\\");
        dir.write(
            "steam/steamapps/libraryfolders.vdf",
            &format!(
                r#""libraryfolders" {{ "0" {{ "path" "relative" }} "1" {{ "path" "{escaped}" "label" "" }} }}"#
            ),
        );
        for library in [&steam, &other] {
            let apps = library.join("steamapps");
            fs::create_dir_all(apps.join("common/Fallout76")).unwrap();
            fs::write(apps.join("common/Fallout76/Fallout76.exe"), "").unwrap();
            fs::write(
                apps.join("appmanifest_1151340.acf"),
                manifest(APP_ID, "Fallout76"),
            )
            .unwrap();
        }
        let game = |library: &Path| library.join("steamapps/common/Fallout76");
        assert_eq!(found(&steam, None), [game(&steam), game(&other)]);

        dir.write("chosen/Fallout76.exe", "");
        let chosen = dir.0.join("chosen");
        assert_eq!(found(&steam, Some(chosen.clone()))[0], chosen);
        assert_eq!(found_after(&steam, None, Some(chosen.clone()))[0], chosen);
        fs::remove_file(chosen.join("Fallout76.exe")).unwrap();
        dir.write(&format!("chosen/Data/modsdata/{TOKEN_FILE}"), "{}");
        assert_eq!(found(&steam, Some(chosen.clone()))[0], chosen);
        assert_eq!(found_after(&steam, None, Some(chosen)).len(), 2);
        assert_eq!(
            found(&steam, Some(dir.0.join("gone"))),
            [game(&steam), game(&other)]
        );
        fs::remove_file(game(&other).join("Fallout76.exe")).unwrap();
        assert_eq!(found(&steam, None), [game(&steam)]);
    }

    #[test]
    fn a_manifest_cannot_leave_the_library() {
        for folder in ["", ".", "..", "a/b", r"a\\b", "C:", "a\nb"] {
            assert_eq!(
                install_folder(&parse_pairs(&manifest(APP_ID, folder))),
                None
            );
        }
        assert_eq!(install_folder(&parse_pairs(&manifest("1", "Game"))), None);
        assert_eq!(
            install_folder(&parse_pairs(&manifest(APP_ID, "Game"))),
            Some("Game")
        );
    }

    #[test]
    fn unescapes_a_path_once() {
        assert_eq!(
            parse_pairs(r#""path" "D:\\\\new\\Games" "bare" "E:\Games" "label" "a \"b\"""#),
            [
                ("path".into(), r"D:\\new\Games".into()),
                ("bare".into(), r"E:\Games".into()),
                ("label".into(), "a \"b\"".into())
            ]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_running_game_wins_over_steam_libraries() {
        let dir = TestDir::new();
        dir.write("steam/steamapps/common/Fallout76/Fallout76.exe", "");
        let game = dir.0.join("steam/steamapps/common/Fallout76");
        let mut process = std::process::Command::new("sleep")
            .arg("30")
            .current_dir(&game)
            .spawn()
            .unwrap();
        let sample = GameSample {
            pids: vec![process.id()],
            input_grab: None,
        };
        let installations = discover(Some(&sample), &Roots::default());
        process.kill().unwrap();
        process.wait().unwrap();
        assert_eq!(
            installations,
            [Installation {
                library: Some(dir.0.join("steam")),
                root: game,
                running: true
            }]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn token_file_follows_the_case_and_link_rules() {
        use std::os::unix::fs::symlink;
        let dir = TestDir::new();
        assert_eq!(token_file(&dir.0), Err(TokenFileError::Missing));

        let odd = dir.write(&format!("DATA/ModsData/{TOKEN_FILE}"), "");
        assert_eq!(token_file(&dir.0), Ok(odd));

        let usual = dir.write(&format!("Data/modsdata/{TOKEN_FILE}"), "");
        assert_eq!(token_file(&dir.0), Ok(usual.clone()));

        symlink(dir.0.join("Data"), dir.0.join("data")).unwrap();
        assert_eq!(token_file(&dir.0), Ok(usual));

        fs::remove_file(dir.0.join("data")).unwrap();
        dir.write(&format!("data/modsdata/{TOKEN_FILE}"), "");
        assert_eq!(token_file(&dir.0), Err(TokenFileError::Ambiguous));
    }

    #[cfg(all(unix, not(feature = "prod")))]
    #[test]
    fn dev_refuses_the_prod_file() {
        let dir = TestDir::new();
        let prod = dir.write("Data/modsdata/textchat.json", "");
        assert_eq!(token_file(&dir.0), Err(TokenFileError::Missing));
        std::os::unix::fs::symlink(prod, dir.0.join("Data/modsdata").join(TOKEN_FILE)).unwrap();
        assert_eq!(token_file(&dir.0), Err(TokenFileError::WrongChannel));
    }
}
