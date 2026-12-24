//! The tests that run a binary of another package than the changed file's.
use super::CargoPlanView;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn reason(root: &Path, changed: &Path) -> String {
    let changed = relative_path(root, changed);
    format!(
        "`{changed}` is used by a binary of another package, \
         so that package's integration tests are selected"
    )
}

pub(super) fn integration_tests_of(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    packages: &BTreeSet<PathBuf>,
) -> Vec<PathBuf> {
    let tests = view.unfiltered_discovered.tests.iter();
    tests
        .filter(|test| packages.iter().any(|p| facts.integration_test_of(test, p)))
        .cloned()
        .collect()
}
