use super::*;

#[inline(never)]
pub(super) fn run_analyze_inner(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    depth: Option<usize>,
) -> Result<Vec<ComponentFacts>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible_paths = snapshot.paths_for(&root);
    let session = AnalysisSession::disabled();
    let request = (&*session, None, None);
    run_analyze_inner_from_visible(&root, file_config, targets, depth, &visible_paths, request)
        .map(|reported| reported.items)
}

pub(super) fn aggregate_children(
    facts: &ComponentFacts,
    file_cache: &mut HashMap<PathBuf, Vec<ComponentFacts>>,
    root: &Path,
    visited: &mut HashSet<String>,
) -> AggregatedFacts {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let entries = std::mem::take(file_cache);
    file_cache.extend(entries.into_iter().map(|(path, components)| {
        (
            crate::codebase::ts_resolver::normalize_path(&path),
            components,
        )
    }));
    // The cached children may sit outside `root`.
    let visible_files = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .chain(file_cache.keys().cloned())
        .collect();
    aggregate_children_from_visible(facts, file_cache, &root, &visible_files, visited)
}

pub(super) fn aggregate_children_from_visible(
    facts: &ComponentFacts,
    file_cache: &mut HashMap<PathBuf, Vec<ComponentFacts>>,
    root: &Path,
    visible_files: &crate::fx::PathSet,
    visited: &mut HashSet<String>,
) -> AggregatedFacts {
    let paths: Vec<PathBuf> = visible_files.iter().cloned().collect();
    let session = AnalysisSession::disabled();
    let imports = ImportSources::from_visible(root, &paths, &session, None).unwrap();
    let lookup = imports.lookup(&session);
    let inputs = ChildInputs {
        visible_files,
        sources: None,
        lookup: &lookup,
        session: &session,
        unread: &RefCell::default(),
    };
    aggregate_children_inner(facts, file_cache, root, &inputs, visited)
}
