use std::path::PathBuf;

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
    pub steam: Vec<PathBuf>,
}
