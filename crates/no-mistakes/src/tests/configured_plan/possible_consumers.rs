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
    let mut origins = BTreeMap::new();
    for (owner, state) in graph.storage_state_projects() {
        if state.file != file {
            continue;
        }
        if let Some(reader) = owner
            .tests
            .iter()
            .find(|test| readers.contains(test.as_path()))
        {
            origins.insert((owner.config.as_deref(), state.project.as_deref()), reader);
        }
    }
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
