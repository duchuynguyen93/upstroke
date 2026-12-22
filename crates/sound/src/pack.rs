//! Recorded sound packs: Mechvibes folders, or a folder with `press/` and `release/`.

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("not a sound pack: {0}")]
    NotAPack(String),
    #[error("cannot read {0}: {1}")]
    Io(PathBuf, String),
    #[error("cannot decode {0}: {1}")]
    Decode(PathBuf, String),
}

/// Name of the pack in `dir`, after checking that it loads.
pub fn inspect(_dir: &Path) -> Result<String, PackError> {
    Err(PackError::NotAPack("not implemented".into()))
}

/// Check `src`, copy only the files it uses into a new folder under `library`, return that folder.
pub fn import(_src: &Path, _library: &Path) -> Result<PathBuf, PackError> {
    Err(PackError::NotAPack("not implemented".into()))
}
