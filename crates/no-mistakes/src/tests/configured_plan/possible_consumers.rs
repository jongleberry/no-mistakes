use super::project_candidates::AffectedProjects;
use super::setup_projects::expand_dependents;
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The configured planner knows project names even when a prerequisite
/// cannot contribute a canonical edge. Keep the evidence in the plan.
pub(in crate::tests) fn storage_consumers<'a>(
    graph: &'a DepGraph,
    file: &Path,
    starts: &[NodeId],
) -> BTreeMap<&'a PathBuf, &'a PathBuf> {
    let readers: BTreeSet<_> = starts.iter().filter_map(NodeId::as_file).collect();
    let origins = reader_owners(graph, file, |path| readers.contains(path));
    let labels = graph
        .playwright_setup_projects()
        .filter(|(owner, setup)| owner.scope.is_none() && !setup.certain)
        .map(|(owner, setup)| (owner.config.as_deref(), setup.name.as_deref()))
        .collect();
    let mut possible = AffectedProjects::default();
    for (key, reader) in origins {
        expand_dependents(
            graph,
            reader,
            &BTreeSet::from([key]),
            &labels,
            vec![(key.0, key.1, true)],
            &mut AffectedProjects::default(),
            &mut possible,
        );
    }
    expand_shared(graph, &labels, &[], &mut possible);
    let mut consumers = BTreeMap::new();
    for (owner, setup) in graph.playwright_setup_projects() {
        let key = (owner.config.as_deref(), setup.name.as_deref());
        if let Some(reader) = possible.files.get(&key).and_then(BTreeSet::first) {
            for test in &owner.tests {
                consumers.entry(test).or_insert(*reader);
            }
        }
    }
    consumers
}

type Key<'a> = (Option<&'a str>, Option<&'a str>);

/// A storage reader can be a prerequisite under another config and name.
fn reader_owners<'a>(
    graph: &'a DepGraph,
    file: &Path,
    eligible: impl Fn(&Path) -> bool,
) -> BTreeMap<Key<'a>, &'a PathBuf> {
    let paths = graph
        .storage_state_projects()
        .filter(|(_, state)| state.file == file)
        .flat_map(|(project, _)| &project.tests)
        .filter(|test| eligible(test))
        .collect::<BTreeSet<_>>();
    let mut owners = BTreeMap::new();
    for (project, setup) in graph.playwright_setup_projects() {
        if let Some(reader) = project.tests.iter().find(|path| paths.contains(*path)) {
            owners.insert((project.config.as_deref(), setup.name.as_deref()), reader);
        }
    }
    owners
}

/// A consumer can itself be a prerequisite under a different identity.
/// Follow proven continuations too, but leave their reasons to graph traversal.
pub(super) fn expand_shared<'a>(
    graph: &'a DepGraph,
    labels: &BTreeSet<Key<'a>>,
    starts: &[&AffectedProjects<'a>],
    possible: &mut AffectedProjects<'a>,
) {
    let mut queue = Vec::new();
    for projects in starts.iter().copied().chain([&*possible]) {
        for (&key, files) in &projects.files {
            queue.extend(files.iter().map(|&file| (key, file)));
        }
    }
    if queue.is_empty() {
        return;
    }
    let mut tests = BTreeMap::new();
    let mut owners = BTreeMap::new();
    // A standalone reader can share specs without declaring setup projects.
    for (owner, state) in graph.storage_state_projects() {
        let key = (owner.config.as_deref(), state.project.as_deref());
        tests
            .entry(key)
            .or_insert_with(BTreeSet::new)
            .extend(&owner.tests);
    }
    for (owner, setup) in graph.playwright_setup_projects() {
        let key = (owner.config.as_deref(), setup.name.as_deref());
        for path in &owner.tests {
            tests.entry(key).or_default().insert(path);
            owners
                .entry(path)
                .or_insert_with(Vec::new)
                .push((key, owner, setup.certain));
        }
    }
    let mut visited = BTreeSet::new();
    let mut seeded = BTreeSet::new();
    while let Some((key, file)) = queue.pop() {
        if !visited.insert((key, file)) {
            continue;
        }
        let mut pending = Vec::new();
        for &path in tests.get(&key).into_iter().flatten() {
            for &(other, owner, certain) in owners.get(path).into_iter().flatten() {
                if other != key {
                    let uncertain =
                        !certain || !owner.matches_setup(&super::relative_path(graph.root(), path));
                    if seeded.insert((file, other, uncertain)) {
                        pending.push((other.0, other.1, uncertain));
                    }
                }
            }
        }
        let mut proven = AffectedProjects::default();
        let mut inferred = AffectedProjects::default();
        expand_dependents(
            graph,
            file,
            &BTreeSet::new(),
            labels,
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
