use super::{Edge, GraphEdgeBuildInputs, GraphFactDiagnostics, GraphFiles, SourceStore};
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
    super::nested_assets::expand(
        inputs,
        assets,
        pending,
        |path| sources.sass_loads(path),
        |path, roots, loads| {
            let mut targets = Vec::new();
            let mut gaps = loads.gaps.clone();
            for (url, import) in &loads.paths {
                match resolve::resolve(inputs.graph_files, path, roots.as_slice(), url, *import) {
                    Ok(target) => targets.push(target),
                    Err(gap) => gaps.push(gap),
                }
            }
            (targets, gaps)
        },
        is_sass,
        |path, gaps| {
            super::nested_assets::record_string_gaps(
                &mut diagnostics.component_resource_gaps,
                path,
                gaps,
            );
        },
    );
}

impl super::DepGraph {
    pub(crate) fn sass_gaps(&self) -> impl Iterator<Item = (&Path, &str)> {
        super::nested_assets::sorted_gaps(
            self.component_resource_gaps
                .iter()
                .filter(|(file, _)| is_sass(file)),
        )
    }
}
