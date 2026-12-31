use super::cargo_plan_entries::{build_cargo_target_entry, CargoTargetSpec};
use super::{CargoPlanView, SelectedTest, TestPlan, Warning};
use crate::tests::configured_plan_candidates::{merge_selected, selected_from_paths};
use crate::tests::plan::relative_path;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::config::v2::schema::CargoTestRunner;
use no_mistakes::fx::PathSet;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod features;
mod reach;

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

fn selection(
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

fn merge_tests(plan: &mut TestPlan, additions: Vec<SelectedTest>) {
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    for (index, test) in plan.selected_tests.iter().enumerate() {
        positions.entry(test.test_file.clone()).or_insert(index);
    }
    for test in additions {
        if let Some(&index) = positions.get(&test.test_file) {
            merge_selected(&mut plan.selected_tests[index], &test);
        } else {
            positions.insert(test.test_file.clone(), plan.selected_tests.len());
            plan.selected_tests.push(test);
        }
    }
}

pub(super) fn append_fallback(
    root: &Path,
    facts: &RustTestFacts,
    view: &CargoPlanView,
    affected: Option<&PathSet>,
    first_change: Option<&PathBuf>,
    selected: &mut BTreeMap<PathBuf, SelectedTest>,
) {
    let mut packages: Vec<_> = view.doc_packages.iter().collect();
    packages.sort();
    for dir in packages {
        if affected.is_some_and(|scope| !scope.contains(dir)) {
            continue;
        }
        let (via, change) = if affected.is_some() {
            ("cargo package fallback", Some(dir))
        } else {
            ("cargo fallback", first_change)
        };
        let Some((key, test)) = selection(root, facts, dir, via, change) else {
            continue;
        };
        selected
            .entry(key)
            .and_modify(|existing| merge_selected(existing, &test))
            .or_insert(test);
    }
}

#[doc(hidden)]
pub fn append_unaccounted(
    root: &Path,
    facts: &RustTestFacts,
    view: &CargoPlanView,
    plan: &mut TestPlan,
) {
    let mut packages: Vec<_> = view.doc_packages.iter().collect();
    packages.sort();
    let additions: Vec<_> = packages
        .into_iter()
        .filter_map(|dir| selection(root, facts, dir, "unaccounted", None))
        .map(|(_, test)| test)
        .collect();
    merge_tests(plan, additions);
}

// A library and its doctests share one file-keyed selection. The execution
// pass still emits separate --lib and --doc commands from that entry's targets.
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
        let mut dirs = PathSet::default();
        if let Some(inputs) = docs.inputs.get(change) {
            dirs.extend(inputs.iter().cloned());
        }
        dirs.extend(reach::dependent_input_packages(graph, change, &docs.inputs));
        if change.ends_with("Cargo.toml") {
            if let Some(manifest) = change.parent() {
                dirs.insert(manifest.to_path_buf());
            }
        }
        for dir in dirs {
            if seen.insert(dir.clone()) {
                for dependent in workspace.transitive_dependents(&dir) {
                    affected.entry(dependent).or_insert(change);
                }
            }
        }
    }
    let mut packages: Vec<_> = view.doc_packages.iter().collect();
    packages.sort();
    let additions: Vec<_> = packages
        .into_iter()
        .filter_map(|dir| {
            let change = affected.get(dir).copied();
            (all || change.is_some())
                .then(|| selection(root, facts, dir, "cargo doctest", change))
                .flatten()
        })
        .map(|(_, test)| test)
        .collect();
    merge_tests(plan, additions);
    plan.selected_tests
        .sort_by(|a, b| a.test_file.cmp(&b.test_file));
    plan.warnings = super::sorted_warnings(std::mem::take(&mut plan.warnings));
    Ok(())
}
