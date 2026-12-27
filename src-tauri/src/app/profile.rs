use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
};

use sha2::{Digest, Sha256};
use tauri::{Wry, path::PathResolver};

use crate::{config, storage::files};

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

    /// The profile beside the executable, and a suffix that separates copies in other folders.
    pub(super) fn portable() -> io::Result<(Self, String)> {
        let executable = std::env::current_exe()?;
        let folder = executable.parent().ok_or(io::ErrorKind::NotFound)?;
        let canonical = folder.canonicalize()?;
        let digest = Sha256::digest(canonical.as_os_str().as_encoded_bytes());
        let suffix = digest[..8].iter().map(|byte| format!("{byte:02x}"));
        Ok((Self::beside(folder)?, suffix.collect()))
    }

    fn beside(folder: &Path) -> io::Result<Self> {
        let root = folder.join("TCOData").join(config::CHANNEL);
        let profile = Self {
            logs: root.join("logs"),
            webview: Some(root.join("Session")),
            root,
        };
        let canonical = folder.canonicalize()?;
        for path in [&profile.root, &profile.logs]
            .into_iter()
            .chain(&profile.webview)
        {
            fs::create_dir_all(path)?;
            if !path.canonicalize()?.starts_with(&canonical) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        // A second start runs this test too, before it hands over to the first.
        let probe = profile.root.join(format!("write-test.{}", process::id()));
        files::replace(&probe, b"").map_err(|_| io::ErrorKind::ReadOnlyFilesystem)?;
        fs::remove_file(probe)?;
        Ok(profile)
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_portable_profile_stays_beside_the_executable() {
        let base = std::env::temp_dir().join(format!("tco-profile-{}", std::process::id()));
        let (folder, elsewhere) = (base.join("app"), base.join("elsewhere"));
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();

        let profile = Profile::beside(&folder).unwrap();
        assert!(profile.root().is_dir() && profile.logs().is_dir());
        let mut entries = fs::read_dir(profile.root()).unwrap().flatten();
        assert!(entries.all(|entry| entry.path().is_dir()));

        fs::remove_dir_all(folder.join("TCOData")).unwrap();
        symlink(&elsewhere, folder.join("TCOData")).unwrap();
        let refused = Profile::beside(&folder).err().map(|error| error.kind());
        fs::remove_dir_all(&base).unwrap();
        assert_eq!(refused, Some(io::ErrorKind::PermissionDenied));
    }
}
