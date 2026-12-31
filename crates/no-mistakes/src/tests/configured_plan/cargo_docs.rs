use super::cargo_plan_entries::{build_cargo_target_entry, CargoTargetSpec};
use crate::tests::configured_plan_candidates::selected_from_paths;
use crate::tests::SelectedTest;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::config::v2::schema::CargoTestRunner;
use no_mistakes::fx::PathSet;
use std::path::{Path, PathBuf};

mod features;
mod reach;
pub use reach::dependent_input_packages;

impl crate::tests::SelectedTest {
    #[doc(hidden)]
    pub fn is_cargo_doctest_only(&self) -> bool {
        !self.targets.is_empty()
            && self.targets.iter().all(|target| {
                target.runner == "cargo" && target.runner_args.iter().any(|arg| arg == "--doc")
            })
    }
}

pub(super) fn allowed(
    facts: &RustTestFacts,
    packages: &PathSet,
    is_allowed: impl Fn(&Path) -> bool,
) -> PathSet {
    facts
        .doctests
        .roots
        .iter()
        .filter(|(dir, root)| packages.contains(*dir) && is_allowed(root))
        .map(|(dir, _)| dir.clone())
        .collect()
}

pub fn selection(
    root: &Path,
    facts: &RustTestFacts,
    dir: &Path,
    via: &str,
    change: Option<&PathBuf>,
) -> Option<(PathBuf, SelectedTest)> {
    let meta = facts.workspace_deps.packages.get(dir)?;
    let library = facts.doctests.roots.get(dir)?;
    let features = features::active(meta);
    let target = build_cargo_target_entry(
        root,
        CargoTestRunner::CargoTest,
        CargoTargetSpec {
            pkg_dir: dir,
            pkg_name: &meta.name,
            manifest_path: &meta.manifest_path,
            flag: Some("--doc"),
            target_name: "",
            features: &features,
            exact_tests: &[],
            module_path: None,
        },
    );
    let mut test = selected_from_paths(root, std::slice::from_ref(library), via, change)
        .into_iter()
        .next()?;
    test.targets.push(target);
    Some((library.clone(), test))
}
