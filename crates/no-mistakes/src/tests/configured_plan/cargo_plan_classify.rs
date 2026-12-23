use super::cargo_plan_targets::CargoPlanView;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct CargoTriggerContext<'a> {
    pub(super) root: &'a Path,
    pub(super) facts: &'a RustTestFacts,
    pub(super) view: &'a CargoPlanView,
    pub(super) traced: &'a HashSet<String>,
}

pub(super) mod narrowing;
mod packages;
mod reasons;
pub(super) mod scope;
pub(super) mod shared;
mod uncertain;

/// Why a file is classified.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scan {
    /// The change names it.
    Changed,
    /// It is unchanged and may read any file, so it keeps the wide result.
    Unbounded,
    /// It is unchanged and only its own package and dependents run it.
    Bounded,
}

pub(super) fn classify_cargo_trigger(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    deleted: bool,
    scan: Scan,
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
    let owner = if scan == Scan::Bounded {
        scope::crate_owner(facts, path)
    } else {
        owner_pkg_dir(facts, view, path)
    };

    if ctx.nested_workspace(path, owner.as_deref()) {
        return;
    }
    if name == Some("Cargo.lock")
        || (view.workspace_config_fallback
            && facts.workspace_deps.workspace_manifests.contains(path))
        || (name == Some("Cargo.toml") && owner.is_none())
    {
        if view.workspace_config_fallback {
            full_suite_reasons.push(format!("`{rel}` affects Cargo workspace dependencies"));
        }
        return;
    }

    if name == Some("Cargo.toml") {
        if let Some(pkg) = owner {
            let deps = facts.workspace_deps.transitive_dependents(&pkg);
            record_pkg_trigger(pkg_triggers, pkg, format!("`{rel}` manifest changed"), deps);
        }
        return;
    }

    let deps = &facts.workspace_deps;
    let requires_rebuild = owner.as_ref().is_some_and(|dir| {
        name == Some("build.rs")
            || deps.ambiguous_dependencies.contains(dir)
            || deps
                .packages
                .get(dir)
                .is_some_and(|meta| meta.proc_macro || meta.build_script.as_deref() == Some(path))
    });
    let rebuild_change =
        scan == Scan::Changed && (requires_rebuild || facts.macro_export_files.contains(path));
    let reason = if rebuild_change {
        Some((
            format!("`{rel}` requires dependent crate rebuild"),
            format!("`{rel}` requires workspace fallback"),
            false,
        ))
    } else if facts.macro_def_files.contains(path)
        || facts.unresolved_fixture_readers.contains(path)
        || facts.unjudgeable_include_files.contains(path)
        || facts.unjudgeable_test_macro_files.contains(path)
        || facts.failed.contains(path)
    {
        let detail = reasons::uncertainty(facts, path)
            .map(|item| reasons::reason(root, path, item))
            .unwrap_or_else(|| {
                format!("`{rel}` contains Cargo syntax that cannot be judged statically")
            });
        Some((detail.clone(), detail, false))
    } else if rel
        .split('/')
        .any(|segment| matches!(segment, "test-cases" | "fixtures"))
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
                record_pkg_trigger(pkg_triggers, pkg, pkg_reason, list);
            }
            None => full_suite_reasons.push(reasons::unknown_scope_reason(global_reason)),
        }
    }
}

pub(super) fn record_pkg_trigger(
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
    pkg: PathBuf,
    reason: String,
    list: Vec<PathBuf>,
) {
    pkg_triggers
        .entry(pkg)
        .and_modify(|(_, existing)| {
            for dep in &list {
                if !existing.contains(dep) {
                    existing.push(dep.clone());
                }
            }
        })
        .or_insert((reason, list));
}

pub(super) fn owner_pkg_dir(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
) -> Option<PathBuf> {
    let dir = scope::crate_owner(facts, path)?;
    (view.configured_packages.is_empty() || view.configured_packages.contains(&dir)).then_some(dir)
}

pub(super) use packages::{test_belongs_to_packages, tests_or_entries_in_packages};
