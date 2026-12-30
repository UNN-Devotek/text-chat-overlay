use std::{fs, path::Path};

use super::opener::open_folder;
use crate::ipc::types::Code;

/// The guide and the licenses. The portable EXE has no files beside it that could hold them.
const DOCUMENTS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/documents.rs"));

/// Writes the documents into the profile and shows them in the file manager.
pub fn open(profile: &Path) -> Result<(), Code> {
    let folder = profile.join("documents");
    write(&folder).map_err(|_| Code::Storage)?;
    open_folder(&folder)
}

fn write(folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    DOCUMENTS
        .iter()
        .try_for_each(|(name, text)| fs::write(folder.join(name), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_license_again_over_an_older_copy() {
        let folder = std::env::temp_dir().join(format!("tco-documents-{}", std::process::id()));
        write(&folder).unwrap();
        fs::write(folder.join("LICENSE.txt"), "old").unwrap();
        write(&folder).unwrap();
        let license = fs::read_to_string(folder.join("LICENSE.txt")).unwrap();
        assert!(license.starts_with("MIT License"));
        fs::remove_dir_all(folder).unwrap();
    }
}
