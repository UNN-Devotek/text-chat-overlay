use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{GAME_EXECUTABLES, has_game};

pub fn steam_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/root",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .iter()
    .map(|relative| home.join(relative))
    .collect()
}

/// Proton can report its loader as the executable, so the working folder counts too.
pub(super) fn running_folder(pid: u32) -> Option<PathBuf> {
    let process = PathBuf::from(format!("/proc/{pid}"));
    let executable = fs::read_link(process.join("exe")).ok();
    executable
        .filter(|path| {
            path.file_name().is_some_and(|name| {
                GAME_EXECUTABLES
                    .iter()
                    .any(|game| name.eq_ignore_ascii_case(game))
            })
        })
        .and_then(|path| path.parent().map(Path::to_owned))
        .or_else(|| {
            fs::read_link(process.join("cwd"))
                .ok()
                .filter(|folder| has_game(folder))
        })
}
