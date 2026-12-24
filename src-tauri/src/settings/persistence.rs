use super::{Store, model::Settings};
use crate::{
    ipc::types::Code,
    storage::files::{self, FileError},
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const LIMIT: usize = 8 * 1024 * 1024;

pub fn file(profile: &Path) -> PathBuf {
    profile.join("settings.json")
}

pub struct Write {
    pub(super) settings: Arc<Settings>,
    pub(super) original: Arc<Value>,
}

fn preserve(target: &mut Value, source: &Value, key: &str) {
    match (target, source) {
        (Value::Object(new), Value::Object(old)) => {
            for (name, value) in old {
                if let Some(child) = new.get_mut(name) {
                    preserve(child, value, name)
                } else if !matches!(key, "colors" | "accounts" | "names")
                    && !(key == "orders" && name == "game")
                {
                    new.insert(name.clone(), value.clone());
                }
            }
        }
        (Value::Array(new), Value::Array(old)) if key == "presets" => {
            for (slot, original) in new.iter_mut().zip(old) {
                preserve(slot, original, "preset")
            }
        }
        _ => {}
    }
}

impl Write {
    pub fn save(&self, profile: &Path) -> Result<(), Code> {
        let mut value = serde_json::to_value(&*self.settings).map_err(|_| Code::Storage)?;
        preserve(&mut value, &self.original, "");
        let bytes = serde_json::to_vec(&value).map_err(|_| Code::Storage)?;
        if bytes.len() > LIMIT {
            return Err(Code::Storage);
        }
        files::replace(&file(profile), &bytes).map_err(problem)
    }
}

fn problem(error: FileError) -> Code {
    if error == FileError::ReadOnly {
        Code::ReadOnly
    } else {
        Code::Storage
    }
}

fn quarantine(path: &Path, stamp: i64) -> bool {
    for offset in 0..100 {
        let backup = path.with_file_name(format!(
            "settings.corrupt-{}.json",
            stamp.saturating_add(offset)
        ));
        match fs::hard_link(path, &backup) {
            Ok(()) => return true,
            Err(_) if backup.exists() => continue,
            // FAT and some network file systems have no hard links.
            Err(_) => return fs::copy(path, &backup).is_ok(),
        }
    }
    false
}

pub fn load(profile: &Path, unix_ms: i64) -> Store {
    let path = file(profile);
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
    {
        return Store::blocked(Code::ReadOnly);
    }
    let bytes = match files::read_bounded(&path, LIMIT) {
        Ok(bytes) => bytes,
        Err(FileError::Missing)
            if path
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
        {
            return Store::default();
        }
        Err(error) => return Store::blocked(problem(error)),
    };
    // Some Windows editors add a byte order mark.
    let json = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let root = serde_json::from_slice(json).unwrap_or(Value::Null);
    match super::load::decode(&root) {
        Ok((settings, warning, migrate)) => Store::new(settings, root, warning, migrate),
        Err(Code::Corrupt)
            if path.symlink_metadata().is_ok_and(|m| m.is_file()) && quarantine(&path, unix_ms) =>
        {
            Store {
                load_notice: Some(Code::Corrupt),
                saved: None,
                due: Some(std::time::Duration::ZERO),
                ..Store::default()
            }
        }
        Err(code) => Store::blocked(code),
    }
}
