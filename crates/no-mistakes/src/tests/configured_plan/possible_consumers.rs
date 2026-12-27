use super::super::configured_plan_candidates::dependency_selection_edge_admissible;
use super::project_candidates::AffectedProjects;
use super::setup_projects::expand_dependents;
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Only inferred consumers need a plan reason. Literal paths belong to the graph.
pub(in crate::tests) fn setup_consumers<'a>(
    index: &super::ProjectConsumers<'a>,
    file: &'a PathBuf,
    root: &Path,
    deleted: bool,
) -> BTreeSet<&'a PathBuf> {
    let mut pending: Vec<_> = if let Some(owners) = index.owners.get(file.as_path()) {
        owners
            .iter()
            .map(|&((config, name), uncertain)| (config, name, uncertain))
            .collect()
    } else if deleted {
        index.deleted_owners(root, file)
    } else {
        return BTreeSet::new();
    };
    let origins = pending
        .iter()
        .map(|&(config, name, _)| (config, name))
        .collect();
    let mut tests = BTreeSet::new();
    let mut seen = BTreeSet::new();
    while !pending.is_empty() {
        let mut possible = AffectedProjects::default();
        expand_dependents(
            index,
            file,
            &origins,
            &mut seen,
            std::mem::take(&mut pending),
            &mut AffectedProjects::default(),
            &mut possible,
        );
        // A possible consumer can be a prerequisite in another config.
        // Even a literal dependency after that first uncertain hop stays possible.
        for key in possible.files.keys() {
            for &test in index.tests.get(key).into_iter().flatten() {
                if tests.insert(test) {
                    for &((config, name), _) in
                        index.owners.get(test.as_path()).into_iter().flatten()
                    {
                        pending.push((config, name, true));
                    }
                }
            }
        }
    }
    tests
}

/// The configured planner knows project names even when a prerequisite
/// cannot contribute a canonical edge. Keep the evidence in the plan.
pub(in crate::tests) fn storage_consumers<'a>(
    graph: &'a DepGraph,
    index: &super::ProjectConsumers<'a>,
    file: &Path,
    starts: &[NodeId],
) -> BTreeMap<&'a PathBuf, &'a PathBuf> {
    let readers: BTreeSet<_> = starts.iter().filter_map(NodeId::as_file).collect();
    let mut origins = BTreeMap::new();
    let mut direct = Vec::new();
    for &path in index.readers.get(file).into_iter().flatten() {
        if readers.contains(path.as_path()) {
            direct.push(path);
            for &(key, _) in index.owners.get(path.as_path()).into_iter().flatten() {
                origins.entry(key).or_insert(path);
            }
        }
    }
    let mut possible = AffectedProjects::default();
    for (key, reader) in origins {
        expand_dependents(
            index,
            reader,
            &BTreeSet::from([key]),
            &mut BTreeSet::new(),
            vec![(key.0, key.1, true)],
            &mut AffectedProjects::default(),
            &mut possible,
        );
    }
    expand_shared(
        graph,
        index,
        direct.into_iter(),
        &AffectedProjects::default(),
        &AffectedProjects::default(),
        &mut possible,
    );
    let mut consumers = BTreeMap::new();
    for (key, readers) in possible.files {
        if let Some(&reader) = readers.first() {
            for &test in index.tests.get(&key).into_iter().flatten() {
                consumers.entry(test).or_insert(reader);
            }
        }
    }
    consumers
}

/// A consumer can itself be a prerequisite under a different identity.
/// Follow proven continuations too, but leave their reasons to graph traversal.
pub(super) fn expand_shared<'a>(
    graph: &'a DepGraph,
    index: &super::ProjectConsumers<'a>,
    direct: impl Iterator<Item = &'a PathBuf>,
    readers: &AffectedProjects<'a>,
    affected: &AffectedProjects<'a>,
    possible: &mut AffectedProjects<'a>,
) -> AffectedProjects<'a> {
    let mut confirmed = AffectedProjects::default();
    let mut queue = direct
        .map(|path| (NodeId::file(path), path))
        .collect::<Vec<_>>();
    for projects in [readers, affected, &*possible] {
        for (&key, files) in &projects.files {
            for &path in index.tests.get(&key).into_iter().flatten() {
                queue.extend(files.iter().map(|&file| (NodeId::file(path), file)));
            }
        }
    }
    let mut visited = std::collections::HashSet::new();
    let mut expanded = BTreeMap::new();
    while let Some((node, file)) = queue.pop() {
        if !visited.insert((node.clone(), file)) {
            continue;
        }
        // Imports can reach a prerequisite under a different config. Only
        // inferred consumers need to be fed back into canonical traversal.
        if let Some(neighbors) = graph.dependents_of_node(&node) {
            for (next, kind) in neighbors {
                if dependency_selection_edge_admissible(*kind, false) {
                    queue.push((next.clone(), file));
                }
            }
        }
        let Some(path) = node.as_file() else { continue };
        let mut pending = Vec::new();
        for &(other, uncertain) in index.owners.get(path).into_iter().flatten() {
            pending.push((other.0, other.1, uncertain));
        }
        if pending.is_empty() {
            continue;
        }
        let mut inferred = AffectedProjects::default();
        expand_dependents(
            index,
            file,
            &BTreeSet::new(),
            expanded.entry(file).or_default(),
            pending,
            &mut confirmed,
            &mut inferred,
        );
        for next in inferred.files.into_keys() {
            // A reader already has a storage reason. A possible cycle
            // through a consumer cannot establish another dependency.
            if readers
                .files
                .get(&next)
                .is_some_and(|paths| paths.contains(file))
            {
                continue;
            }
            if possible.files.entry(next).or_default().insert(file) {
                for &test in index.tests.get(&next).into_iter().flatten() {
                    queue.push((NodeId::file(test), file));
                }
            }
        }
    }
    confirmed
}
