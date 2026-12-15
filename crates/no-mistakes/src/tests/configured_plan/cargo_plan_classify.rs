use super::cargo_plan_targets::CargoPlanView;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::fx::{fx_set, PathSet};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub(super) fn classify_cargo_trigger(
    root: &Path,
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
    deleted: bool,
    traced: &HashSet<String>,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) {
    let rel = relative_path(root, path);
    let name = path.file_name().and_then(|n| n.to_str());
    let owner = owner_pkg_dir(facts, view, path);

    if name == Some("Cargo.lock")
        || facts.workspace_deps.workspace_manifests.contains(path)
        || (name == Some("Cargo.toml") && owner.is_none())
    {
        full_suite_reasons.push(format!("`{rel}` affects Cargo workspace dependencies"));
        return;
    }

    if name == Some("Cargo.toml") {
        if let Some(pkg) = owner {
            let deps = facts.workspace_deps.transitive_dependents(&pkg);
            pkg_triggers
                .entry(pkg)
                .or_insert_with(|| (format!("`{rel}` manifest changed"), deps));
        }
        return;
    }

    let is_build = owner.as_ref().is_some_and(|pkg| {
        name == Some("build.rs")
            || facts
                .workspace_deps
                .packages
                .get(pkg)
                .and_then(|meta| meta.build_script.as_deref())
                == Some(path)
    });
    let is_proc_macro = owner.as_ref().is_some_and(|pkg| {
        facts
            .workspace_deps
            .packages
            .get(pkg)
            .is_some_and(|meta| meta.proc_macro)
    });
    if is_build || is_proc_macro || facts.macro_export_files.contains(path) {
        match owner {
            Some(pkg) => {
                let deps = facts.workspace_deps.transitive_dependents(&pkg);
                pkg_triggers
                    .entry(pkg)
                    .or_insert_with(|| (format!("`{rel}` requires dependent crate rebuild"), deps));
            }
            None => full_suite_reasons.push(format!("`{rel}` requires workspace fallback")),
        }
        return;
    }

    if facts.macro_def_files.contains(path)
        || facts.unjudgeable_include_files.contains(path)
        || facts.unjudgeable_test_macro_files.contains(path)
        || facts.failed.contains(path)
    {
        match owner {
            Some(pkg) => {
                let reason = format!("`{rel}` contains unjudgeable Cargo syntax");
                pkg_triggers.entry(pkg.clone()).or_insert((reason, vec![pkg]));
            }
            None => full_suite_reasons.push(format!("`{rel}` could not be parsed statically")),
        }
        return;
    }

    let is_fixture = path
        .components()
        .any(|c| matches!(c.as_os_str().to_str(), Some("test-cases" | "fixtures")));
    if is_fixture && !traced.contains(&rel) {
        match owner {
            Some(pkg) => {
                let reason = format!("fixture `{rel}` matched no static Cargo test reference");
                pkg_triggers.entry(pkg.clone()).or_insert((reason, vec![pkg]));
            }
            None => full_suite_reasons.push(format!(
                "fixture `{rel}` matched no static Cargo test reference"
            )),
        }
        return;
    }

    let is_rs = path.extension().is_some_and(|ext| ext == "rs");
    if is_rs && (deleted || owner.is_some()) && !traced.contains(&rel) {
        match owner {
            Some(pkg) => {
                let reason = format!("`{rel}` did not trace to any specific Cargo test");
                pkg_triggers.entry(pkg.clone()).or_insert((reason, vec![pkg]));
            }
            None => full_suite_reasons
                .push(format!("`{rel}` did not trace to a configured Cargo package")),
        }
    }
}

pub(super) fn owner_pkg_dir(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
) -> Option<PathBuf> {
    let dir = facts
        .owner(path)
        .map(Path::to_path_buf)
        .or_else(|| {
            path.ancestors()
                .skip(1)
                .find(|a| facts.workspace_deps.packages.contains_key(*a))
                .map(Path::to_path_buf)
        })?;
    (view.configured_packages.is_empty() || view.configured_packages.contains(&dir)).then_some(dir)
}

pub(super) fn tests_or_entries_in_packages(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    packages: &PathSet,
) -> Vec<PathBuf> {
    let mut seen = fx_set();
    let mut out = Vec::new();
    for path in &view.unfiltered_discovered.tests {
        if owner_pkg_dir(facts, view, path).is_some_and(|dir| packages.contains(&dir))
            && seen.insert(path.clone())
        {
            out.push(path.clone());
        }
    }
    for dir in packages {
        if out.iter().any(|p| owner_pkg_dir(facts, view, p).as_ref() == Some(dir)) {
            continue;
        }
        if let Some(meta) = facts.workspace_deps.packages.get(dir) {
            for target in &meta.targets {
                if target.enabled && seen.insert(target.entry.clone()) {
                    out.push(target.entry.clone());
                }
            }
        }
    }
    out
}

pub(super) fn entry_targets_for_path(
    root: &Path,
    runner: no_mistakes::config::v2::schema::CargoTestRunner,
    facts: &RustTestFacts,
    path: &Path,
) -> Vec<no_mistakes::codebase::test_discovery::TestExecutionTarget> {
    let mut out = Vec::new();
    for (dir, meta) in &facts.workspace_deps.packages {
        for target in &meta.targets {
            if target.enabled && target.entry == path {
                let mut runner_args = vec![
                    "--manifest-path".into(),
                    no_mistakes::codebase::ts_source::relative_slash_path(root, &meta.manifest_path),
                    "-p".into(),
                    meta.name.clone(),
                    target.flag.into(),
                ];
                if target.flag != "--lib" {
                    runner_args.push(target.name.clone());
                }
                let scope = no_mistakes::codebase::ts_source::relative_slash_path(root, dir);
                out.push(no_mistakes::codebase::test_discovery::TestExecutionTarget {
                    runner: "cargo".into(),
                    config: Some(if scope.is_empty() { ".".into() } else { scope }),
                    workspace: false,
                    project: Some(meta.name.clone()),
                    base_command: no_mistakes::codebase::test_discovery::cargo_base_command(runner),
                    runner_args,
                });
            }
        }
    }
    out
}
