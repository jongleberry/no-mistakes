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

/// Proven paths already come from storage traversal. Supplement only the
/// relationships that cannot appear there, keeping the original reasons intact.
pub(super) fn shared_dependencies<'a>(
    graph: &'a DepGraph,
    file: &'a PathBuf,
    readers: &[(Option<&str>, Option<&str>, bool)],
    labels: &BTreeSet<Key<'a>>,
    possible: &mut AffectedProjects<'a>,
) {
    for key in reader_owners(graph, file, |_| true).into_keys() {
        if readers
            .iter()
            .any(|&(config, name, _)| (config, name) == key)
        {
            continue;
        }
        expand_dependents(
            graph,
            file,
            &BTreeSet::from([key]),
            labels,
            vec![(key.0, key.1, false)],
            &mut AffectedProjects::default(),
            possible,
        );
    }
}
