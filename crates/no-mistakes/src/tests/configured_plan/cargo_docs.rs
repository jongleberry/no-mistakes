use super::cargo_plan_entries::{build_cargo_target_entry, CargoTargetSpec};
use super::{CargoPlanView, TestPlan, Warning};
use crate::tests::configured_plan_candidates::selected_from_paths;
use crate::tests::plan::relative_path;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::config::v2::schema::CargoTestRunner;
use no_mistakes::fx::PathSet;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl crate::tests::SelectedTest {
    #[doc(hidden)]
    pub fn is_cargo_doctest(&self) -> bool {
        self.targets.iter().any(|target| {
            target.runner == "cargo" && target.runner_args.get(4).is_some_and(|arg| arg == "--doc")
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

// A library and its doctests can share a file. Append after the ordinary
// file-keyed selection so neither command absorbs the other.
pub(super) fn append(
    prepared: &PreparedTestPlanRequest,
    view: Option<&CargoPlanView>,
    changes: &[PathBuf],
    plan: &mut TestPlan,
    all: bool,
) -> anyhow::Result<()> {
    let Some(view) = view else { return Ok(()) };
    let root = &prepared.root;
    let graph = prepared.graph()?;
    let facts = graph.rust_test_facts();
    let docs = &facts.doctests;
    let workspace = &facts.workspace_deps;
    for (path, dirs) in &docs.computed {
        if !dirs.is_disjoint(&view.configured_packages) {
            plan.warnings.push(Warning {
                r#type: "cargo-doctest-path".into(),
                file: relative_path(root, path),
                line: None,
                message: "Cannot resolve a computed doc path. Use a literal include_str! path or run cargo test --doc for the package.".into(),
            });
        }
    }
    let mut affected = BTreeMap::new();
    let mut seen = PathSet::default();
    for change in changes {
        let inputs = docs.inputs.get(change).into_iter().flatten();
        let manifest = change.parent().filter(|_| change.ends_with("Cargo.toml"));
        for dir in inputs.map(PathBuf::as_path).chain(manifest) {
            if seen.insert(dir.to_owned()) {
                for dependent in workspace.transitive_dependents(dir) {
                    affected.entry(dependent).or_insert(change);
                }
            }
        }
    }
    let mut packages: Vec<_> = view.doc_packages.iter().collect();
    packages.sort();
    for dir in packages {
        let Some(meta) = workspace.packages.get(dir) else {
            continue;
        };
        let change = affected.get(dir).copied();
        if !all && change.is_none() {
            continue;
        }
        let library = &docs.roots[dir];
        let target = build_cargo_target_entry(
            root,
            CargoTestRunner::CargoTest,
            CargoTargetSpec {
                pkg_dir: dir,
                pkg_name: &meta.name,
                manifest_path: &meta.manifest_path,
                flag: Some("--doc"),
                target_name: "",
                exact_tests: &[],
                module_path: None,
            },
        );
        for mut test in
            selected_from_paths(root, std::slice::from_ref(library), "cargo doctest", change)
        {
            test.targets.push(target.clone());
            plan.selected_tests.push(test);
        }
    }
    plan.selected_tests
        .sort_by(|a, b| a.test_file.cmp(&b.test_file));
    plan.warnings = super::sorted_warnings(std::mem::take(&mut plan.warnings));
    Ok(())
}
