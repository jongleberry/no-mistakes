use super::{DepGraph, EdgeKind, HashSet, NodeId, PathParents, VecDeque};
use std::path::PathBuf;

/// Only follow registrations forward from a changed container. A class change
/// must not fan out through its container to every other service.
pub(in crate::tests) fn seed_services(
    graph: &DepGraph,
    visited: &mut HashSet<NodeId>,
    parents: &mut PathParents,
    queue: &mut VecDeque<NodeId>,
) {
    let mut index = 0;
    while let Some(current) = queue.get(index).cloned() {
        index += 1;
        let NodeId::File(path) = &current else {
            continue;
        };
        if !yaml(path) {
            continue;
        }
        for (target, kind) in graph.dependencies_of_node(&current).into_iter().flatten() {
            if *kind == EdgeKind::PhpUse && visited.insert(target.clone()) {
                parents.insert(target.clone(), (current.clone(), *kind));
                queue.push_back(target.clone());
            }
        }
    }
}

/// Service containers and the YAML they import already have service
/// diagnostics, so unaccounted-input warnings do not apply to them.
pub(super) fn service_container_files(
    graph: &DepGraph,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
) -> HashSet<String> {
    let mut pending = Vec::new();
    for app_root in crate::codebase::lang_frontends::configured_roots(
        &prepared.root,
        &prepared.config.tests.php.apps,
    ) {
        for name in [
            "services.yaml",
            "services.yml",
            "services_test.yaml",
            "services_test.yml",
        ] {
            let path = app_root.join("config").join(name);
            if prepared
                .source_store()
                .inventory()
                .id_for_path(&path)
                .is_some()
            {
                pending.push(path);
            }
        }
    }

    let mut services = HashSet::new();
    while let Some(path) = pending.pop() {
        if !services.insert(path.clone()) {
            continue;
        }
        for (target, kind) in graph
            .dependencies_of_node(&NodeId::file(&path))
            .into_iter()
            .flatten()
        {
            if *kind != EdgeKind::PhpUse {
                continue;
            }
            if let Some(target) = target.as_file().filter(|path| yaml(path)) {
                pending.push(target.to_path_buf());
            }
        }
    }
    services
        .into_iter()
        .map(|path: PathBuf| super::relative_path(&prepared.root, &path))
        .collect()
}

/// A retained class edge proves reachability, but cannot rule out missing
/// tests. Propagate gaps only through YAML importers, including import cycles.
pub(super) fn incomplete_services(
    graph: &DepGraph,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
) -> HashSet<String> {
    use crate::codebase::lang_frontends::source_text::SourceLanguage;
    let mut pending = prepared
        .source_store()
        .unread_sources(|path, lang| lang == SourceLanguage::Php && yaml(path))
        .into_keys()
        .map(NodeId::file)
        .collect::<Vec<_>>();
    let mut incomplete = HashSet::new();
    while let Some(node) = pending.pop() {
        let Some(path) = node.as_file() else { continue };
        if !incomplete.insert(super::relative_path(&prepared.root, path)) {
            continue;
        }
        for (reader, kind) in graph.dependents_of_node(&node).into_iter().flatten() {
            if *kind == EdgeKind::PhpUse && reader.as_file().is_some_and(yaml) {
                pending.push(reader.clone());
            }
        }
    }
    incomplete
}

pub(super) fn yaml(path: &std::path::Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("yaml" | "yml")
    )
}
