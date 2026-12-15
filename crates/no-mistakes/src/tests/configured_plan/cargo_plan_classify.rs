use super::cargo_plan_targets::CargoPlanView;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::fx::{fx_set, PathSet};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct CargoTriggerContext<'a> {
    pub(super) root: &'a Path,
    pub(super) facts: &'a RustTestFacts,
    pub(super) view: &'a CargoPlanView,
    pub(super) traced: &'a HashSet<String>,
}

pub(super) fn classify_cargo_trigger(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    deleted: bool,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) {
    let CargoTriggerContext {
        root,
        facts,
        view,
        traced,
    } = *ctx;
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
    let reason = if is_build || is_proc_macro || facts.macro_export_files.contains(path) {
        Some((
            format!("`{rel}` requires dependent crate rebuild"),
            format!("`{rel}` requires workspace fallback"),
            false,
        ))
    } else if facts.macro_def_files.contains(path)
        || facts.unjudgeable_include_files.contains(path)
        || facts.unjudgeable_test_macro_files.contains(path)
        || facts.failed.contains(path)
    {
        Some((
            format!("`{rel}` contains unjudgeable Cargo syntax"),
            format!("`{rel}` could not be parsed statically"),
            true,
        ))
    } else if path
        .components()
        .any(|c| matches!(c.as_os_str().to_str(), Some("test-cases" | "fixtures")))
        && !traced.contains(&rel)
    {
        let msg = format!("fixture `{rel}` matched no static Cargo test reference");
        Some((msg.clone(), msg, true))
    } else if path.extension().is_some_and(|ext| ext == "rs")
        && (deleted || owner.is_some())
        && !traced.contains(&rel)
    {
        Some((
            format!("`{rel}` did not trace to any specific Cargo test"),
            format!("`{rel}` did not trace to a configured Cargo package"),
            true,
        ))
    } else {
        None
    };

    if let Some((pkg_reason, global_reason, self_only)) = reason {
        match owner {
            Some(pkg) => {
                let list = if self_only {
                    vec![pkg.clone()]
                } else {
                    facts.workspace_deps.transitive_dependents(&pkg)
                };
                pkg_triggers.entry(pkg).or_insert((pkg_reason, list));
            }
            None => full_suite_reasons.push(global_reason),
        }
    }
}

pub(super) fn owner_pkg_dir(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
) -> Option<PathBuf> {
    let dir = facts.owner(path).map(Path::to_path_buf).or_else(|| {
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
        if out
            .iter()
            .any(|p| owner_pkg_dir(facts, view, p).as_ref() == Some(dir))
        {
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
                    no_mistakes::codebase::ts_source::relative_slash_path(
                        root,
                        &meta.manifest_path,
                    ),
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
