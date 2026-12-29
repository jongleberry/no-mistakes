use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn same_graph_universe(
    primary_files: &[PathBuf],
    graph_visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> bool {
    let primary_visible: HashSet<&Path> = primary_files.iter().map(PathBuf::as_path).collect();
    if primary_visible.len() != graph_visible.visible_len() {
        return false;
    }
    let graph_paths = graph_visible.visible_cache_key();
    graph_paths
        .iter()
        .all(|path| primary_visible.contains(path.as_path()))
}

impl super::super::GraphFiles {
    pub(in crate::codebase::dependencies::graph) fn matches_visible(
        &self,
        files: &[PathBuf],
    ) -> bool {
        // Prepared requests normally carry the same sorted inventory. Avoid
        // hashing it and cloning every visible path just to prove equality.
        files
            .iter()
            .map(|p| p.as_os_str())
            .eq(self.iter_visible().map(|p| p.as_os_str()))
            || same_graph_universe(files, self)
    }
}
