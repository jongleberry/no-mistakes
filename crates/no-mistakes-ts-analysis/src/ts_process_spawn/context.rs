//! The file being read, and the edges its launches resolve to.

use super::launch::Launch;
use super::resolve::{looks_like_file_path, resolve_entry_file};
use super::SpawnEdge;
use std::path::{Path, PathBuf};

pub(super) struct SpawnContext<'a> {
    pub(super) file_path: &'a Path,
    pub(super) root: &'a Path,
    pub(super) visible_files: Option<&'a dyn crate::ts_resolver::VisiblePathLookup>,
    pub(super) semantic: Option<&'a oxc_semantic::Semantic<'a>>,
}

impl SpawnContext<'_> {
    pub(super) fn resolve(&self, token: &str, cwd: Option<&str>) -> Option<PathBuf> {
        resolve_entry_file(token, cwd, self.file_path, self.root, self.visible_files)
    }

    /// Adds an edge for the script and for each loaded file that exists.
    /// `offset` is where the launching call starts.
    pub(super) fn push(
        &self,
        launch: Launch,
        cwd: Option<&str>,
        offset: Option<u32>,
        out: &mut Vec<SpawnEdge>,
    ) {
        // A bare loaded name, as in `--import tsx`, is a package.
        let loaded = launch.loaded.iter().filter(|m| looks_like_file_path(m));
        for token in launch.script.iter().chain(loaded) {
            if let Some(entry) = self.resolve(token, cwd) {
                out.push(SpawnEdge {
                    spawner: self.file_path.to_path_buf(),
                    entry,
                    offset,
                });
            }
        }
    }
}
