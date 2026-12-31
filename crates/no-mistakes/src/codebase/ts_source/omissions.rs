use super::{discover_files_from_visible, discover_source_files_from_visible, FileInventory};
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

    #[doc(hidden)]
    pub fn omitted_package_sources(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        python: bool,
        rust: bool,
    ) -> Vec<PathBuf> {
        if self.omitted.is_empty() || !(python || rust) {
            return Vec::new();
        }
        let packages = [
            ("py", python, &config.tests.python.packages),
            ("rs", rust, &config.tests.rust.packages),
        ];
        let scopes: Vec<_> = packages
            .into_iter()
            .filter(|(_, enabled, _)| *enabled)
            .flat_map(|(ext, _, dirs)| {
                dirs.iter().map(move |dir| {
                    let path = crate::config::resolve(root, Path::new(dir));
                    (ext, crate::codebase::ts_resolver::normalize_path(&path))
                })
            })
            .collect();
        discover_files_from_visible(root, &config.filesystem.skip_directories, &self.omitted)
            .into_iter()
            .filter(|path| {
                scopes.iter().any(|(ext, dir)| {
                    path.extension().is_some_and(|value| value == *ext) && path.starts_with(dir)
                })
            })
            .collect()
    }

    #[doc(hidden)]
    pub fn omitted_sources(&self, root: &Path, skip: &[String]) -> Vec<PathBuf> {
        if self.omitted.is_empty() {
            return Vec::new();
        }
        discover_source_files_from_visible(root, skip, &self.omitted)
    }
}

#[doc(hidden)]
pub fn checkout_warning(count: usize) -> String {
    format!(
        "File list incomplete. Missing tracked source files: {count} (sparse checkout or skip-worktree). \
         Run `git sparse-checkout disable` or, for manually skipped files, \
         `git update-index --no-skip-worktree -- <path>` then `git restore -- <path>`."
    )
}
