use super::{discover_source_files_from_visible, FileInventory};
use std::path::{Path, PathBuf};

impl FileInventory {
    // A skip-worktree bit alone does not prove absence. Classification has
    // already checked these entries, including materialized sparse paths.
    pub(super) fn record_omissions(&mut self, mut skipped: Vec<PathBuf>) {
        skipped.retain(|path| self.id_for_path(path).is_none());
        skipped.sort_unstable();
        skipped.dedup();
        self.omitted = skipped;
    }

    pub(crate) fn omitted_sources(&self, root: &Path, skip: &[String]) -> Vec<PathBuf> {
        if self.omitted.is_empty() {
            return Vec::new();
        }
        discover_source_files_from_visible(root, skip, &self.omitted)
    }
}

pub(crate) fn checkout_warning(count: usize) -> String {
    format!(
        "File list incomplete. Missing tracked source files: {count} (sparse checkout or skip-worktree). \
         Run `git sparse-checkout disable` or, for manually skipped files, \
         `git update-index --no-skip-worktree -- <path>` then `git restore -- <path>`."
    )
}
