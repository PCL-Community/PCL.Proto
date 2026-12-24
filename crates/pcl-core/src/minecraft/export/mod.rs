pub mod loader;
#[cfg(feature = "community")]
pub mod resource;
pub mod version;

use std::path::PathBuf;

/// RAII guard that cleans up a temporary staging file on drop.
pub(crate) struct TempFile(pub(crate) PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
