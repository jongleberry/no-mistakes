use super::{
    Edge, EdgeKind, GraphEdgeBuildInputs, GraphFactDiagnostics, GraphFiles, NodeId, SourceStore,
};
use crate::fx::FxHashSet;
use std::path::Path;
use std::sync::Arc;

mod angular;
mod resolve;

// Runner inventories include tracked deletions so a removed partial still
// identifies the stylesheet that used to load it.
fn candidate(files: &GraphFiles, path: &Path) -> bool {
    files
        .resource_candidates()
        .binary_search_by(|file| crate::codebase::ts_source::cmp_os_str_paths(file, path))
        .is_ok()
}

fn is_sass(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("scss" | "sass")
    )
}

// Seed only from asset edges. A shared partial may resolve against different
// project roots, but its syntax is independent of the importing component.
pub(super) fn expand(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
    assets: &mut Vec<Edge>,
    diagnostics: &mut GraphFactDiagnostics,
) {
    let mut pending = Vec::new();
    for (from, to, _) in assets.iter() {
        if let (Some(owner), Some(sheet)) =
            (from.as_file(), to.as_file().filter(|path| is_sass(path)))
        {
            let roots = angular::include_paths(inputs, sources, owner);
            pending.push((sheet.to_owned(), Arc::new(roots)));
        }
    }
    pending.sort_unstable();
    let mut visited = FxHashSet::default();
    while let Some((path, roots)) = pending.pop() {
        if !visited.insert((path.clone(), roots.clone())) {
            continue;
        }
        let loads = sources.sass_loads(&path);
        let mut gaps = loads.gaps.clone();
        for (url, import) in &loads.paths {
            match resolve::resolve(inputs.graph_files, &path, &roots, url, *import) {
                Ok(target) => {
                    assets.push((
                        NodeId::file_in(&inputs.interner, &path),
                        NodeId::file_in(&inputs.interner, &target),
                        EdgeKind::AssetImport,
                    ));
                    if is_sass(&target) {
                        pending.push((target, roots.clone()));
                    }
                }
                Err(gap) => gaps.push(gap),
            }
        }
        if !gaps.is_empty() {
            diagnostics
                .component_resource_gaps
                .entry(path)
                .or_insert_with(|| gaps.join("; "));
        }
    }
}

impl super::DepGraph {
    pub(crate) fn sass_gaps(&self) -> impl Iterator<Item = (&Path, &str)> {
        let mut gaps: Vec<_> = self
            .component_resource_gaps
            .iter()
            .filter(|(file, _)| is_sass(file))
            .map(|(file, gap)| (file.as_path(), gap.as_str()))
            .collect();
        gaps.sort_unstable();
        gaps.into_iter()
    }
}
