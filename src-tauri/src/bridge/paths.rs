use crate::storage::installations::Installation;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The user folder of the game's Proton prefix, relative to a Steam library.
pub(super) const PROTON_USER: &str = "steamapps/compatdata/1151340/pfx/drive_c/users/steamuser";

const XSCAL_FILE: &str = "textchatbridge.json";
const ZFE_FILE: &str = "Storage/TextChatServerBridge/state.json";

pub enum Fallback<'a> {
    Windows {
        documents: Option<&'a Path>,
        local: Option<&'a Path>,
    },
    Proton {
        libraries: &'a [PathBuf],
    },
}

/// In the order in which they supply the data.
pub fn discover(installs: &[Installation], fallback: Fallback<'_>) -> Vec<PathBuf> {
    let running = installs.iter().any(|i| i.running);
    let mut paths = vec![];
    let mut add = |path: PathBuf| {
        let path = resolve(&path);
        if paths.len() < 64 && !paths.contains(&path) {
            paths.push(path);
        }
    };
    for (folder, file) in [("modsdata", XSCAL_FILE), ("ZFE", ZFE_FILE)] {
        for install in installs.iter().filter(|i| !running || i.running) {
            for base in folders(&install.root, folder) {
                add(base.join(file))
            }
        }
    }
    match fallback {
        Fallback::Windows { documents, local } => {
            if let Some(dir) = documents {
                add(dir.join("My Games/Fallout 76/ZFE").join(ZFE_FILE))
            }
            if let Some(dir) = local {
                add(dir.join("ZFE").join(ZFE_FILE))
            }
        }
        Fallback::Proton { libraries } => {
            let known = installs
                .iter()
                .find(|i| i.running && i.library.is_some())
                .and_then(|i| i.library.as_ref());
            for library in known
                .into_iter()
                .chain(libraries.iter().filter(|_| known.is_none()).take(16))
            {
                let user = library.join(PROTON_USER);
                for folder in [
                    "Documents/My Games/Fallout 76",
                    "My Documents/My Games/Fallout 76",
                    "AppData/Local",
                ] {
                    add(user.join(folder).join("ZFE").join(ZFE_FILE));
                }
            }
        }
    }
    paths
}

// The mod may create the file and some of its parents after discovery.
fn resolve(path: &Path) -> PathBuf {
    for ancestor in path.ancestors() {
        if let Ok(mut resolved) = ancestor.canonicalize()
            && let Ok(suffix) = path.strip_prefix(ancestor)
        {
            if !suffix.as_os_str().is_empty() {
                resolved.push(suffix);
            }
            return resolved;
        }
    }
    path.to_owned()
}

fn folders(root: &Path, name: &str) -> Vec<PathBuf> {
    let default = root.join("Data").join(name);
    let mut paths = vec![];
    for base in ["Data", "data"] {
        let dir = root.join(base).join(name);
        if dir.is_dir() {
            paths.push(dir)
        }
    }
    if paths.is_empty() && cfg!(target_os = "linux") {
        for base in matching(root, "Data") {
            paths.extend(matching(&base, name));
        }
    }
    if paths.is_empty() {
        paths.push(default)
    }
    paths
}

fn matching(root: &Path, name: &str) -> Vec<PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().eq_ignore_ascii_case(name) && entry.path().is_dir())
        .take(64)
        .map(|e| e.path())
        .collect()
}

pub fn read(path: &Path) -> Option<super::Export> {
    let bytes = crate::storage::files::read_bounded(path, super::export::LIMIT).ok()?;
    super::parse(&bytes)
}
