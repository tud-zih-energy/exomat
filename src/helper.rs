//! Utilities

pub mod archivist;
pub mod errors;
pub mod fs_names;
pub mod logging;

use errors::Result;
use std::path::Path;
use tracing::trace;

/// cp -r src_dir/* dst_dir
///
/// dst_dir must exist!
pub fn cp_recursive_content(src_dir: &Path, dst_dir: &Path) -> Result<()> {
    for entry in std::fs::read_dir(src_dir)? {
        let entry = entry?;
        let entry_src = entry.path();
        let entry_dst = dst_dir.join(entry.file_name());

        if entry_src.is_dir() {
            trace!("traversing into {}", entry_src.display());
            std::fs::create_dir(&entry_dst)?;
            cp_recursive_content(&entry_src, &entry_dst)?;
        } else if entry_src.is_file() || entry_src.is_symlink() {
            trace!("copying {} to {}", entry_src.display(), entry_dst.display());
            std::fs::copy(&entry_src, &entry_dst)?;
        }
    }

    Ok(())
}
