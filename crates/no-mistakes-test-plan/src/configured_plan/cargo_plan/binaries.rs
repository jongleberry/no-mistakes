//! The tests that run a binary of another package than the changed file's.
use super::CargoPlanView;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes_core::tests::plan::relative_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Pick<'a> {
    pub(super) changed: &'a PathBuf,
    pub(super) packages: &'a BTreeSet<PathBuf>,
    pub(super) tests: Vec<PathBuf>,
    pub(super) reason: String,
}

/// One pick for each changed file that has an integration test left to add
/// after the plan's filters.
pub fn picks<'a>(
    root: &'a Path,
    facts: &'a RustTestFacts,
    view: &'a CargoPlanView,
    changed: &'a BTreeMap<PathBuf, BTreeSet<PathBuf>>,
) -> impl Iterator<Item = Pick<'a>> {
    let targets = &view.filtered_discovered.targets_by_path;
    changed.iter().filter_map(move |(changed, packages)| {
        // Not `candidate_test_set`: it lacks custom harnesses, which a
        // fallback must run.
        let mut tests: Vec<_> = view
            .filtered_discovered
            .tests
            .iter()
            .filter(|test| targets.get(*test).is_some_and(|t| !t.is_empty()))
            .filter(|test| packages.iter().any(|p| facts.integration_test_of(test, p)))
            .cloned()
            .collect();
        tests.sort_unstable();
        let reason = format!(
            "`{}` is used by a binary of another package, \
             so that package's integration tests are selected",
            relative_path(root, changed)
        );
        (!tests.is_empty()).then_some(Pick {
            changed,
            packages,
            tests,
            reason,
        })
    })
}
