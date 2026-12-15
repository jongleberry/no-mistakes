use super::{CargoPlanView, SelectedTest};
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn collect_traced_changed_files(
    root: &Path,
    view: &CargoPlanView,
    selected_map: &BTreeMap<PathBuf, SelectedTest>,
    traced_changed_files: &HashSet<String>,
    graph: &DepGraph,
) -> HashSet<String> {
    let mut traced = traced_changed_files.clone();
    // A computed edge selects a candidate. Only a confirmed path to a
    // runnable test can suppress fallback for the same changed fixture.
    let possible = &graph.rust_test_facts().computed_fixture_readers;
    let resolve = |file: &String| crate::config::resolve(root, Path::new(file));
    let targets = &view.filtered_discovered.targets_by_path;
    // Direct selection consumes the reader before dependency reasons are
    // attached. Recover only a confirmed edge to a selected runnable reader.
    traced.retain(|file| {
        let fixture = resolve(file);
        let Some(computed) = possible.get(&fixture) else {
            return true;
        };
        graph
            .dependents_of_node(&NodeId::file(&fixture))
            .into_iter()
            .flatten()
            .any(|(node, kind)| {
                matches!(node, NodeId::File(reader) if *kind == EdgeKind::Resource
                && !computed.contains(reader.as_ref())
                && selected_map.contains_key(reader.as_ref())
                && targets.get(reader.as_ref()).is_some_and(|items| !items.is_empty()))
            })
    });
    traced.extend(view.disabled_changes.iter().cloned());
    let tests = &view.candidate_test_set;
    traced.extend(tests.iter().map(|p| relative_path(root, p)));
    for (test_path, test) in selected_map {
        for reason in &test.reasons {
            if let Some(readers) = possible.get(&resolve(&reason.changed_file)) {
                let reader = reason.path.get(1).map(resolve);
                if reader.is_none_or(|file| readers.contains(&file))
                    || targets.get(test_path).is_none_or(Vec::is_empty)
                {
                    continue;
                }
            }
            traced.insert(reason.changed_file.clone());
        }
    }
    traced
}
