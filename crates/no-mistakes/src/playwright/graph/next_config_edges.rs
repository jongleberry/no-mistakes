use super::{Edge, EdgeKind, NodeId, Path, PathInterner, PlaywrightEdge, RepoPath};
use crate::codebase::playwright_hooks::PlaywrightNavigations;
use crate::playwright::analysis::context::RouteIndex;

pub(super) fn dependencies(
    root: &Path,
    index: &RouteIndex,
    visits: &[PlaywrightEdge],
    navigations: &mut PlaywrightNavigations,
    (interner, files): (&PathInterner, &super::HashSet<super::PathBuf>),
) -> Vec<Edge> {
    let Some(path) = &index.next_config else {
        return Vec::new();
    };
    if let Some(message) = &index.config_warning {
        navigations
            .config_warnings
            .insert(path.clone(), message.clone());
    }
    let uncertain: std::collections::BTreeSet<_> = navigations
        .opened
        .iter()
        .filter(|(_, url)| index.uncertain_alias(url))
        .map(|(spec, _)| {
            spec.strip_prefix(root)
                .unwrap_or(spec)
                .display()
                .to_string()
        })
        .collect();
    if !uncertain.is_empty() {
        let file = path.strip_prefix(root).unwrap_or(path).display();
        let specs = uncertain.into_iter().collect::<Vec<_>>().join(", ");
        navigations.config_warnings.insert(path.clone(), format!(
            "{file}: cannot resolve every Next.js destination for {specs}. The plan includes possible config dependencies."
        ));
    }
    if !files.contains(path) {
        return Vec::new();
    }
    let node = NodeId::file_in(interner, path);
    let dependency = |spec: &Path| {
        files.contains(spec).then(|| {
            (
                NodeId::file_in(interner, spec),
                node.clone(),
                EdgeKind::RouteTest,
            )
        })
    };
    let pages = visits.iter().filter_map(|visit| {
        let PlaywrightEdge::Route { test_file, url, .. } = visit else {
            return None;
        };
        index
            .uses_config(url)
            .then(|| RepoPath::resolve_os_path(root, test_file.as_str()))
            .and_then(|spec| dependency(&spec))
    });
    let opened = navigations
        .opened
        .iter()
        .filter(|(_, url)| index.uses_config(url))
        .filter_map(|(spec, _)| dependency(spec));
    pages.chain(opened).collect()
}

// Config candidates explain omissions without creating a proven route edge.
pub(super) fn possible(index: &RouteIndex, url: Option<&str>) -> Option<std::path::PathBuf> {
    use no_mistakes_playwright::matcher;
    let config = index.next_config.as_ref()?;
    if index.possible_mount(url) || index.aliases.possible_capture(url) {
        return Some(config.clone());
    }
    let folded = url.map(str::to_ascii_lowercase);
    let reference = folded.as_deref().map(matcher::reference_segments);
    index
        .aliases
        .entries
        .keys()
        .any(|source| {
            reference.as_ref().is_none_or(|parts| {
                matcher::can_match_segments(parts, &matcher::pattern_segments(source))
            })
        })
        .then(|| config.clone())
}
