use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use std::path::{Path, PathBuf};

/// What one analysis needs to resolve a statically written read.
pub(crate) struct ScanContext<'a> {
    pub(crate) root: &'a Path,
    pub(crate) files: PathSet,
    /// Package directories that hold another package below them.
    pub(crate) nested: PathSet,
}

impl ScanContext<'_> {
    // Only an existing file proves what is read. A symlink could read another
    // file than the one its path names, so it does not count.
    pub(super) fn target(&self, owner: &Path, relative: &str) -> Option<PathBuf> {
        let written = owner.join(relative.trim_start_matches('/'));
        let target = self.files.get(&normalize_path(&written))?;
        let inside = target.strip_prefix(self.root).ok()?;
        let real = std::fs::canonicalize(&written).ok()?;
        (real == std::fs::canonicalize(self.root).ok()?.join(inside)).then(|| target.clone())
    }
}
