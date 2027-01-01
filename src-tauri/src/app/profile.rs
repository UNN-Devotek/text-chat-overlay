use std::{
    fs, io,
    path::{Path, PathBuf},
};

use tauri::{Wry, path::PathResolver};

use crate::{config, settings, storage::files};

/// Where this edition keeps its data.
pub(super) struct Profile {
    root: PathBuf,
    logs: PathBuf,
    /// None where the default folder of the system applies.
    webview: Option<PathBuf>,
}

impl Profile {
    pub(super) fn installed(paths: &PathResolver<Wry>) -> tauri::Result<Self> {
        let profile = Self {
            root: paths.app_config_dir()?,
            logs: paths.app_log_dir()?,
            webview: None,
        };
        fs::create_dir_all(&profile.root)?;
        Ok(profile)
    }

    pub(super) fn portable(
        paths: &PathResolver<Wry>,
        legacy_identifier: &str,
    ) -> tauri::Result<Self> {
        let profile = Self::portable_at(paths.app_local_data_dir()?)?;
        if settings::file(profile.root())
            .symlink_metadata()
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            let executable = std::env::current_exe()?;
            let folder = executable
                .parent()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            let source = legacy_source(folder, legacy_identifier)?;
            if let Some(source) = source {
                profile.import_legacy(&source)?;
            }
        }
        Ok(profile)
    }

    fn portable_at(root: PathBuf) -> io::Result<Self> {
        let parent = root.parent().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(parent)?;
        let expected = parent
            .canonicalize()?
            .join(root.file_name().ok_or(io::ErrorKind::NotFound)?);
        let profile = Self {
            logs: root.join("logs"),
            webview: Some(root.join("Session")),
            root,
        };
        for path in [&profile.root, &profile.logs]
            .into_iter()
            .chain(&profile.webview)
        {
            fs::create_dir_all(path)?;
            if !path.canonicalize()?.starts_with(&expected) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        let probe = profile
            .root
            .join(format!("write-test.{}", std::process::id()));
        files::replace(&probe, b"").map_err(|_| io::ErrorKind::ReadOnlyFilesystem)?;
        fs::remove_file(probe)?;
        Ok(profile)
    }

    fn import_legacy(&self, source: &Path) -> io::Result<()> {
        const SETTINGS_LIMIT: usize = 8 * 1024 * 1024;
        const CREDENTIAL_LIMIT: usize = 65_536;
        // Stage both files before copying either. Settings is the last file to commit.
        let saved = stage_import(
            &settings::file(source),
            &settings::file(self.root()),
            SETTINGS_LIMIT,
        )?;
        if let Some(saved) = saved {
            if let Some(credential) = stage_import(
                &source.join("credential.dat"),
                &self.credential(),
                CREDENTIAL_LIMIT,
            )? {
                credential.commit(|| Ok(())).map_err(file_error)?;
            }
            saved.commit(|| Ok(())).map_err(file_error)?;
        }
        Ok(())
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    pub(super) fn credential(&self) -> PathBuf {
        self.root.join("credential.dat")
    }

    pub(super) fn panel_record(&self) -> PathBuf {
        self.root.join("panel-recovery.json")
    }

    pub(super) fn logs(&self) -> &Path {
        &self.logs
    }

    pub(super) fn webview(&self) -> Option<&Path> {
        self.webview.as_deref()
    }
}

fn stage_import(source: &Path, target: &Path, limit: usize) -> io::Result<Option<files::Staged>> {
    match target.symlink_metadata() {
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    match source.symlink_metadata() {
        Ok(metadata) if !metadata.is_file() => return Err(io::ErrorKind::PermissionDenied.into()),
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let data = files::read_bounded(source, limit).map_err(file_error)?;
    files::Staged::write(target, &data)
        .map(Some)
        .map_err(file_error)
}

fn file_error(error: files::FileError) -> io::Error {
    io::Error::other(format!("{error:?}"))
}

fn legacy_source(folder: &Path, identifier: &str) -> io::Result<Option<PathBuf>> {
    let beside = legacy_directory(folder)?;
    #[cfg(windows)]
    if let Some(running) =
        crate::platform::windows::portable_source(folder, identifier, beside.is_some())?
    {
        return legacy_directory(&running);
    }
    #[cfg(not(windows))]
    let _ = identifier;
    Ok(beside)
}

fn legacy_directory(folder: &Path) -> io::Result<Option<PathBuf>> {
    let root = folder.join("TCOData").join(config::CHANNEL);
    match settings::file(&root).symlink_metadata() {
        Ok(_) if root.canonicalize()?.starts_with(folder.canonicalize()?) => Ok(Some(root)),
        Ok(_) => Err(io::ErrorKind::PermissionDenied.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn portable_migration_preserves_the_shared_profile_and_the_original_files() {
        let dir = files::testing::TestDir::new();
        let channel = config::CHANNEL;
        let file = dir.write(
            &format!("old/TCOData/{channel}/settings.json"),
            r#"{"theme":"amber"}"#,
        );
        let credential = dir.write(&format!("old/TCOData/{channel}/credential.dat"), "sealed");
        let installed = dir.write("appdata/text-chat-overlay/settings.json", "installed-only");
        let profile =
            Profile::portable_at(dir.0.join("appdata/text-chat-overlay.portable")).unwrap();
        let source = legacy_directory(&dir.0.join("old")).unwrap().unwrap();
        profile.import_legacy(&source).unwrap();
        assert_eq!(
            fs::read(settings::file(profile.root())).unwrap(),
            fs::read(&file).unwrap()
        );
        assert_eq!(
            fs::read(profile.credential()).unwrap(),
            fs::read(&credential).unwrap()
        );
        fs::write(settings::file(profile.root()), "updated").unwrap();
        profile.import_legacy(&source).unwrap();
        assert_eq!(
            fs::read(settings::file(profile.root())).unwrap(),
            b"updated"
        );
        assert_eq!(fs::read(installed).unwrap(), b"installed-only");
        assert_eq!(fs::read(credential).unwrap(), b"sealed");
    }

    #[test]
    fn portable_profile_rejects_directories_and_legacy_files_linked_elsewhere() {
        let dir = files::testing::TestDir::new();
        let outside = dir.write("elsewhere/settings.json", "{}");
        let linked = dir.0.join("portable");
        symlink(outside.parent().unwrap(), &linked).unwrap();
        assert_eq!(
            Profile::portable_at(linked).err().unwrap().kind(),
            io::ErrorKind::PermissionDenied
        );

        let profile = Profile::portable_at(dir.0.join("safe")).unwrap();
        let source = dir.0.join("old");
        fs::create_dir(&source).unwrap();
        symlink(outside, source.join("settings.json")).unwrap();
        assert_eq!(
            profile.import_legacy(&source).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert!(!settings::file(profile.root()).exists());
    }
}
