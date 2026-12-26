use super::cargo_plan::deleted::{classify_deleted_include, deleted_rs_self_only};
use super::cargo_plan_targets::CargoPlanView;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::fx::{fx_set, PathSet};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct CargoTriggerContext<'a> {
    pub(super) root: &'a Path,
    pub(super) facts: &'a RustTestFacts,
    pub(super) graph: &'a DepGraph,
    pub(super) view: &'a CargoPlanView,
    pub(super) traced: &'a HashSet<String>,
    pub(super) binary: &'a HashSet<String>,
    pub(super) unit_only: &'a PathSet,
    pub(super) changed: &'a [PathBuf],
}

mod scope;
pub(super) use scope::record_pkg_trigger;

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
        ..
    } = *ctx;
    let rel = relative_path(root, path);
    let name = path.file_name().and_then(|n| n.to_str());
    let owner = owner_pkg_dir(facts, view, path);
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

    let is_rs = path.extension().is_some_and(|ext| ext == "rs");
    if deleted {
        classify_deleted_include(ctx, path, &rel, full_suite_reasons, pkg_triggers);
    }
    let reason = if requires_crate_rebuild(facts, owner.as_deref(), path, name) {
        Some((
            format!("`{rel}` requires dependent crate rebuild"),
            format!("`{rel}` requires workspace fallback"),
            false,
        ))
    } else if is_unjudgeable_file(facts, path) {
        if owner.is_none() {
            full_suite_reasons.extend(ctx.unlisted_trigger(path, &rel, pkg_triggers));
            return;
        }
        let why = ctx.unjudgeable(path, &rel);
        Some((why.clone(), why, false))
    } else if ctx.untraced_fixture(&rel) {
        let msg = format!("fixture `{rel}` matched no static Cargo test reference");
        let self_only = !(deleted && is_rs) || deleted_rs_self_only(owner.as_deref(), path);
        Some((msg.clone(), msg, self_only))
    } else if is_rs && (deleted || owner.is_some()) && !traced.contains(&rel) {
        let (pkg, global) = ctx.untraced(path, &rel);
        let self_only = !deleted || deleted_rs_self_only(owner.as_deref(), path);
        Some((pkg, global, self_only))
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

pub(super) fn test_belongs_to_packages(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
    packages: &PathSet,
) -> bool {
    owner_pkg_dir(facts, view, path).is_some_and(|dir| packages.contains(&dir))
        || facts
            .test_module_targets
            .get(path)
            .is_some_and(|targets| targets.iter().any(|t| packages.contains(&t.package_dir)))
}

pub(super) fn tests_or_entries_in_packages(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    packages: &PathSet,
) -> Vec<PathBuf> {
    let mut seen = fx_set();
    let mut out = Vec::new();
    for path in &view.unfiltered_discovered.tests {
        if test_belongs_to_packages(facts, view, path, packages) && seen.insert(path.clone()) {
            out.push(path.clone());
        }
    }
    for dir in packages {
        if out.iter().any(|p| {
            owner_pkg_dir(facts, view, p).as_ref() == Some(dir)
                || facts
                    .test_module_targets
                    .get(p)
                    .is_some_and(|targets| targets.iter().any(|t| &t.package_dir == dir))
        }) {
            continue;
        }
        if let Some(meta) = facts.workspace_deps.packages.get(dir) {
            for target in &meta.targets {
                if target.enabled
                    && view.allowed_fallback_entries.contains(&target.entry)
                    && seen.insert(target.entry.clone())
                {
                    out.push(target.entry.clone());
                }
            }
        }
    }
    out
}

fn requires_crate_rebuild(
    f: &RustTestFacts,
    owner: Option<&Path>,
    p: &Path,
    n: Option<&str>,
) -> bool {
    let d = &f.workspace_deps;
    f.macro_export_files.contains(p)
        || owner.is_some_and(|dir| {
            n == Some("build.rs")
                || d.ambiguous_dependencies.contains(dir)
                || d.packages
                    .get(dir)
                    .is_some_and(|m| m.proc_macro || m.build_script.as_deref() == Some(p))
        })
}

fn is_unjudgeable_file(f: &RustTestFacts, p: &Path) -> bool {
    f.macro_def_files.contains(p)
        || f.unresolved_fixture_readers.contains(p)
        || f.unjudgeable_include_files.contains(p)
        || f.unjudgeable_test_macro_files.contains(p)
        || f.failed.contains(p)
}
