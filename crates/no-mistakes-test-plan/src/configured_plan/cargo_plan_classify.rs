use super::cargo_plan::deleted::{classify_deleted_include, deleted_rs_self_only};
use super::cargo_plan_targets::CargoPlanView;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::fx::{fx_set, PathSet};
use no_mistakes_core::tests::plan::relative_path;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub struct CargoTriggerContext<'a> {
    pub(super) root: &'a Path,
    pub(super) facts: &'a RustTestFacts,
    pub(super) graph: &'a DepGraph,
    pub(super) view: &'a CargoPlanView,
    pub(super) traced: &'a HashSet<String>,
    pub(super) binary: &'a HashSet<String>,
    pub(super) unit_only: &'a PathSet,
    pub(super) changed: &'a [PathBuf],
    pub(super) links: Option<&'a no_mistakes_core::codebase::dependencies::graph::LinkedInputs>,
}

mod helpers;
mod scope;
pub use helpers::record_pkg_trigger;
use helpers::{is_unjudgeable_file, requires_crate_rebuild};

pub fn classify_cargo_trigger(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    real_path: &Path,
    deleted: bool,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) -> bool {
    let CargoTriggerContext {
        root,
        facts,
        view,
        traced,
        ..
    } = *ctx;
    let rel = relative_path(root, real_path);
    let match_rel = relative_path(root, path);
    let name = path.file_name().and_then(|n| n.to_str());
    let owner = owner_pkg_dir(facts, view, path);
    if ctx.nested_workspace(path, owner.as_deref()) {
        return false;
    }
    if name == Some("Cargo.lock")
        || (view.workspace_config_fallback
            && facts.workspace_deps.workspace_manifests.contains(path))
        || (name == Some("Cargo.toml") && owner.is_none())
    {
        if view.workspace_config_fallback {
            full_suite_reasons.push(format!("`{rel}` affects Cargo workspace dependencies"));
        }
        return view.workspace_config_fallback;
    }
    if name == Some("Cargo.toml") {
        let Some(pkg) = owner else { return false };
        let deps = facts.workspace_deps.transitive_dependents(&pkg);
        record_pkg_trigger(pkg_triggers, pkg, format!("`{rel}` manifest changed"), deps);
        return true;
    }

    let is_rs = path.extension().is_some_and(|ext| ext == "rs");
    if deleted {
        classify_deleted_include(ctx, path, &rel, full_suite_reasons, pkg_triggers);
    }
    let reason = if requires_crate_rebuild(facts, owner.as_deref(), path) {
        if !deleted && ctx.changed_unlisted_source(path, owner.as_deref()) {
            let before = full_suite_reasons.len();
            full_suite_reasons.extend(ctx.unlisted_trigger(path, &rel, None));
            if full_suite_reasons.len() != before {
                return true;
            }
        }
        Some((
            format!("`{rel}` requires dependent crate rebuild"),
            format!("`{rel}` requires workspace fallback"),
            false,
        ))
    } else if is_unjudgeable_file(facts, path) {
        if owner.is_none() {
            let before = (full_suite_reasons.len(), pkg_triggers.len());
            full_suite_reasons.extend(ctx.unlisted_trigger(path, &rel, Some(pkg_triggers)));
            return (full_suite_reasons.len(), pkg_triggers.len()) != before;
        }
        let why = ctx.unjudgeable(path, &rel);
        Some((why.clone(), why, false))
    } else if ctx.untraced_fixture(&match_rel, &rel) {
        let msg = format!("fixture `{rel}` matched no static Cargo test reference");
        let self_only = !(deleted && is_rs) || deleted_rs_self_only(owner.as_deref(), path);
        Some((msg.clone(), msg, self_only))
    } else if !deleted && ctx.changed_unlisted_source(path, owner.as_deref()) {
        let before = full_suite_reasons.len();
        full_suite_reasons.extend(ctx.unlisted_trigger(path, &rel, None));
        return full_suite_reasons.len() != before;
    } else if is_rs && (deleted || owner.is_some()) && !traced.contains(&rel) {
        let (pkg, global) = ctx.untraced(path, &rel);
        let self_only = !deleted || deleted_rs_self_only(owner.as_deref(), path);
        Some((pkg, global, self_only))
    } else {
        None
    };

    if let Some((pkg_reason, global_reason, self_only)) = reason {
        // Keep the conservative package selection even for a removed test
        // entry. Only helpers need the warning about unknown test users.
        let entry = deleted
            && is_rs
            && owner
                .as_deref()
                .is_some_and(|pkg| facts.integration_entry(path, pkg));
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
        return !entry;
    }
    false
}

pub fn owner_pkg_dir(facts: &RustTestFacts, view: &CargoPlanView, path: &Path) -> Option<PathBuf> {
    let dir = facts.owner(path).map(Path::to_path_buf).or_else(|| {
        path.ancestors()
            .skip(1)
            .find(|a| facts.workspace_deps.packages.contains_key(*a))
            .map(Path::to_path_buf)
    })?;
    (view.configured_packages.is_empty() || view.configured_packages.contains(&dir)).then_some(dir)
}

pub fn test_belongs_to_packages(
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

pub fn tests_or_entries_in_packages(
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
