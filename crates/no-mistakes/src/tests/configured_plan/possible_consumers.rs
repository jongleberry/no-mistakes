use super::project_candidates::AffectedProjects;
use super::setup_projects::expand_dependents;
use crate::codebase::dependencies::graph::NodeId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The configured planner knows project names even when a prerequisite
/// cannot contribute a canonical edge. Keep the evidence in the plan.
pub(in crate::tests) fn storage_consumers<'a>(
    index: &super::ProjectConsumers<'a>,
    file: &Path,
    starts: &[NodeId],
) -> BTreeMap<&'a PathBuf, &'a PathBuf> {
    let readers: BTreeSet<_> = starts.iter().filter_map(NodeId::as_file).collect();
    let mut origins = BTreeMap::new();
    for &path in index.readers.get(file).into_iter().flatten() {
        if readers.contains(path.as_path()) {
            for &(key, _) in index.owners.get(path).into_iter().flatten() {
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
            vec![(key.0, key.1, true)],
            &mut AffectedProjects::default(),
            &mut possible,
        );
    }
    expand_shared(index, &[], &mut possible);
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
    index: &super::ProjectConsumers<'a>,
    starts: &[&AffectedProjects<'a>],
    possible: &mut AffectedProjects<'a>,
) {
    let mut queue = Vec::new();
    for projects in starts.iter().copied().chain([&*possible]) {
        for (&key, files) in &projects.files {
            queue.extend(files.iter().map(|&file| (key, file)));
        }
    }
    let mut visited = BTreeSet::new();
    let mut seeded = BTreeSet::new();
    while let Some((key, file)) = queue.pop() {
        if !visited.insert((key, file)) {
            continue;
        }
        let mut pending = Vec::new();
        for &path in index.tests.get(&key).into_iter().flatten() {
            for &(other, uncertain) in index.owners.get(path).into_iter().flatten() {
                if other != key && seeded.insert((file, other, uncertain)) {
                    pending.push((other.0, other.1, uncertain));
                }
            }
        }
        let mut proven = AffectedProjects::default();
        let mut inferred = AffectedProjects::default();
        expand_dependents(
            index,
            file,
            &BTreeSet::new(),
            pending,
            &mut proven,
            &mut inferred,
        );
        queue.extend(
            proven
                .files
                .keys()
                .chain(inferred.files.keys())
                .map(|&next| (next, file)),
        );
        for next in inferred.files.into_keys() {
            possible.files.entry(next).or_default().insert(file);
        }
    }
}
