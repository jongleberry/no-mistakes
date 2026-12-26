use anyhow::Result;
use std::path::Path;

/// Reject a project root that is not a directory. Every command would answer
/// it with an empty result, which reads as "nothing found".
pub fn ensure_root_directory(root: &Path) -> Result<()> {
    if root.is_dir() {
        return Ok(());
    }
    if root.exists() {
        anyhow::bail!("root is not a directory: {}", root.display());
    }
    anyhow::bail!("root directory does not exist: {}", root.display())
}
