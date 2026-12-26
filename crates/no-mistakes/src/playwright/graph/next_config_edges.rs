use super::{Edge, EdgeKind, NodeId, Path, PathInterner, PlaywrightEdge, RepoPath};
use crate::codebase::playwright_hooks::PlaywrightNavigations;
use crate::playwright::analysis::context::RouteIndex;

pub(super) fn dependencies(
    root: &Path,
    index: &RouteIndex,
    visits: &[PlaywrightEdge],
    navigations: &mut PlaywrightNavigations,
    interner: &PathInterner,
) -> Vec<Edge> {
    let Some(path) = &index.next_config else {
        return Vec::new();
    };
    if let Some(message) = &index.config_warning {
        navigations
            .config_warnings
            .insert(path.clone(), message.clone());
    }
    let node = NodeId::file_in(interner, path);
    let dependency = |spec: &Path| {
        (
            NodeId::file_in(interner, spec),
            node.clone(),
            EdgeKind::RouteTest,
        )
    };
    let pages = visits.iter().filter_map(|visit| {
        let PlaywrightEdge::Route { test_file, url, .. } = visit else {
            return None;
        };
        index
            .uses_config(url)
            .then(|| dependency(&RepoPath::resolve_os_path(root, test_file.as_str())))
    });
    let opened = navigations
        .opened
        .iter()
        .filter(|(_, url)| index.uses_config(url))
        .map(|(spec, _)| dependency(spec));
    pages.chain(opened).collect()
}
