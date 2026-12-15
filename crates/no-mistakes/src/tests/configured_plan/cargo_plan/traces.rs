use super::{CargoPlanView, SelectedTest};
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn collect_traced_changed_files(
    root: &Path,
    view: &CargoPlanView,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    dependencies: Vec<SelectedTest>,
    facts: &RustTestFacts,
) -> HashSet<String> {
    let mut traced = HashSet::new();
    let possible = &facts.computed_fixture_readers;
    let resolve = |file: &String| crate::config::resolve(root, Path::new(file));
    let targets = &view.filtered_discovered.targets_by_path;
    // The dependency pass precedes direct selection. Preserve its exact
    // runnable reasons on the selected test for both fallback and CI accounting.
    for candidate in dependencies {
        let path = resolve(&candidate.test_file);
        for reason in candidate.reasons {
            if targets.get(&path).is_none_or(Vec::is_empty) {
                continue;
            }
            if let Some(computed) = possible.get(&resolve(&reason.changed_file)) {
                if reason
                    .path
                    .get(1)
                    .map(resolve)
                    .is_none_or(|p| computed.contains(&p))
                {
                    continue;
                }
            } else {
                traced.insert(reason.changed_file.clone());
            }
            if let Some(test) = selected_map.get_mut(&path) {
                if !test.reasons.contains(&reason) {
                    test.reasons.push(reason);
                }
            }
        }
    }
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
