use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use crate::ipc::types::Code;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    Missing,
    NotRegular,
    TooLarge,
    /// Another program wrote the file during the read.
    Changed,
    ReadOnly,
    Superseded,
    Io(io::ErrorKind),
}

impl From<io::Error> for FileError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::Missing,
            kind => Self::Io(kind),
        }
    }
}

impl From<FileError> for Code {
    fn from(error: FileError) -> Self {
        match error {
            FileError::ReadOnly => Self::ReadOnly,
            _ => Self::Storage,
        }
    }
}

pub(super) fn check_direct_file(path: &Path) -> Result<(), FileError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() => Err(FileError::NotRegular),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Follows links. Never blocks on a pipe or a device.
pub fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, FileError> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "linux")]
    {
        const O_NONBLOCK: i32 = 0o4000;
        std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, O_NONBLOCK);
    }
    let file = options.open(path)?;
    let before = file.metadata()?;
    if !before.is_file() {
        return Err(FileError::NotRegular);
    }
    let mut bytes = Vec::new();
    (&file).take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(FileError::TooLarge);
    }
    let after = file.metadata()?;
    if after.len() != bytes.len() as u64 || before.modified()? != after.modified()? {
        return Err(FileError::Changed);
    }
    Ok(bytes)
}

/// Replaces the file, or the target of a link, in one step. The folder must exist.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    Staged::write(path, bytes)?.commit(|| Ok(()))
}

/// A complete private copy beside the file it will replace. Dropping it removes the copy.
pub struct Staged {
    temp: PathBuf,
    target: PathBuf,
}

impl Staged {
    pub fn write(path: &Path, bytes: &[u8]) -> Result<Self, FileError> {
        let target = resolve(path)?;
        match fs::metadata(&target) {
            Ok(found) if !found.is_file() => return Err(FileError::NotRegular),
            Ok(found) if found.permissions().readonly() => return Err(FileError::ReadOnly),
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let mut name = target.file_name().ok_or(FileError::NotRegular)?.to_owned();
        name.push(format!(
            ".tco.{}.{:016x}.tmp",
            std::process::id(),
            rand::random::<u64>()
        ));
        let temp = target.with_file_name(name);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temp)?;
        let staged = Self { temp, target };
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        Ok(staged)
    }

    /// `check` runs immediately before each attempt and its error ends the commit. Can block
    /// for 500 ms on Windows.
    pub fn commit(self, check: impl Fn() -> Result<(), FileError>) -> Result<(), FileError> {
        let mut delays = [50, 150, 300].into_iter();
        loop {
            check()?;
            let Err(error) = fs::rename(&self.temp, &self.target) else {
                break;
            };
            match delays.next() {
                Some(delay) if is_locked(&error) => {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                }
                _ => return Err(error.into()),
            }
        }
        // The replacement is already visible and some file systems cannot sync a folder.
        #[cfg(target_os = "linux")]
        if let Some(folder) = self.target.parent()
            && let Err(error) = fs::File::open(folder).and_then(|folder| folder.sync_all())
        {
            log::warn!(error:? = error.kind(); "folder not synced");
        }
        Ok(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temp);
    }
}

/// Removes copies that a crash left beside `path`. Copies of this process stay.
pub fn remove_stale(path: &Path) -> Result<(), FileError> {
    check_direct_file(path)?;
    let target = resolve(path)?;
    let (Some(folder), Some(name)) = (target.parent(), target.file_name()) else {
        return Ok(());
    };
    let prefix = format!("{}.tco.", name.to_string_lossy());
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let is_ours = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix)?.strip_suffix(".tmp"))
            .and_then(|middle| middle.split_once('.'))
            .is_some_and(|(pid, nonce)| {
                pid.parse().is_ok_and(|pid: u32| pid != std::process::id())
                    && nonce.len() == 16
                    && nonce.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if is_ours {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn resolve(path: &Path) -> Result<PathBuf, FileError> {
    match fs::canonicalize(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if fs::symlink_metadata(path).is_ok_and(|found| found.is_symlink()) {
                return Err(FileError::NotRegular);
            }
            let folder = path.parent().ok_or(FileError::NotRegular)?;
            let name = path.file_name().ok_or(FileError::NotRegular)?;
            Ok(fs::canonicalize(folder)?.join(name))
        }
        resolved => Ok(resolved?),
    }
}

fn is_locked(error: &io::Error) -> bool {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    cfg!(windows)
        && matches!(
            error.raw_os_error(),
            Some(ACCESS_DENIED | SHARING_VIOLATION)
        )
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// A disposable folder with a canonical path.
    pub(crate) struct TestDir(pub PathBuf);

    impl TestDir {
        pub(crate) fn new() -> Self {
            let name = format!("tco-test-{:016x}", rand::random::<u64>());
            let path = std::env::temp_dir().join(name);
            fs::create_dir(&path).unwrap();
            Self(fs::canonicalize(path).unwrap())
        }

        pub(crate) fn write(&self, relative: &str, text: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{testing::TestDir, *};

    fn names(dir: &TestDir) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn reads_only_regular_files_up_to_the_limit() {
        let dir = TestDir::new();
        let file = dir.write("a", "1234");
        assert_eq!(read_bounded(&file, 4), Ok(b"1234".to_vec()));
        assert_eq!(read_bounded(&file, 3), Err(FileError::TooLarge));
        assert_eq!(
            read_bounded(&dir.0.join("none"), 4),
            Err(FileError::Missing)
        );
        #[cfg(unix)]
        for special in [&dir.0, Path::new("/dev/zero")] {
            assert_eq!(read_bounded(special, 4), Err(FileError::NotRegular));
        }
    }

    #[test]
    fn a_failed_replacement_keeps_the_file_and_leaves_no_copy() {
        let dir = TestDir::new();
        let file = dir.write("a", "old");
        let staged = Staged::write(&file, b"new").unwrap();
        assert_eq!(
            staged.commit(|| Err(FileError::Superseded)),
            Err(FileError::Superseded)
        );

        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions.clone()).unwrap();
        assert_eq!(replace(&file, b"new"), Err(FileError::ReadOnly));
        assert_eq!(fs::read(&file).unwrap(), b"old");
        assert_eq!(names(&dir), ["a"]);

        #[cfg(windows)]
        {
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            fs::set_permissions(&file, permissions).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn replacement_is_private_and_keeps_a_link() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = TestDir::new();
        let file = dir.write("real/a", "old");
        let link = dir.0.join("link");
        symlink(&file, &link).unwrap();
        replace(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );

        fs::remove_file(&file).unwrap();
        assert_eq!(replace(&link, b"new"), Err(FileError::NotRegular));
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    }

    #[test]
    fn cleanup_removes_only_own_copies() {
        let dir = TestDir::new();
        let file = dir.write("a.json", "");
        dir.write("a.json.tco.12.0123456789abcdef.tmp", "");
        dir.write("a.json.tco.12.tmp", "");
        dir.write("b.json.tco.12.0123456789abcdef.tmp", "");
        remove_stale(&file).unwrap();
        assert_eq!(
            names(&dir),
            [
                "a.json",
                "a.json.tco.12.tmp",
                "b.json.tco.12.0123456789abcdef.tmp"
            ]
        );
    }
}
