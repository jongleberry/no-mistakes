use super::super::cargo_plan_classify::{record_pkg_trigger, CargoTriggerContext};
use crate::tests::changed_files::ChangedFiles;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::{
    RustTestFacts, WorkspaceDepGraph,
};
use no_mistakes::codebase::dependencies::graph::{EdgeKind, NodeId};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Combines diff-reported deletions with explicitly named manual paths that
/// are missing on disk yet still known to Git (excluding misspelled/unknown paths).
pub(in crate::tests::configured_plan) fn cargo_deleted_files(
    collected: &ChangedFiles,
    existing_changed: &[PathBuf],
    root: &Path,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for path in &collected.deleted {
        if seen.insert(path.clone()) {
            out.push(path.clone());
        }
    }
    if collected.manual_files.is_empty() {
        return out;
    }
    let existing: HashSet<&Path> = existing_changed.iter().map(PathBuf::as_path).collect();
    let unknown: HashSet<&str> = collected
        .unknown_files
        .iter()
        .map(|w| w.file.as_str())
        .collect();
    for path in &collected.manual_files {
        if existing.contains(path.as_path()) {
            continue;
        }
        let rel = relative_path(root, path);
        if !unknown.contains(rel.as_str()) && seen.insert(path.clone()) {
            out.push(path.clone());
        }
    }
    out
}

/// Records fallback triggers for packages whose Rust files still reference a
/// deleted file via `include_str!`, `include_bytes!`, `include!`, or
/// manifest-relative fixture paths, querying canonical `DepGraph` edges and
/// bounding unlisted readers by their configured transitive dependents and
/// workspace binaries.
pub(in crate::tests::configured_plan) fn classify_deleted_include(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    rel: &str,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) {
    let Some(neighbors) = ctx.graph.dependents_of_node(&NodeId::file(path)) else {
        return;
    };
    let readers: BTreeSet<&Path> = neighbors
        .iter()
        .filter(|(_, kind)| matches!(kind, EdgeKind::Resource | EdgeKind::RustUse))
        .filter_map(|(neighbor, _)| neighbor.as_file())
        .filter(|reader| reader.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    for reader in readers {
        let reader_rel = relative_path(ctx.root, reader);
        let reason = format!("`{rel}` was deleted while still included by `{reader_rel}`");
        let owners = unfiltered_owner_pkg_dirs(ctx.facts, reader);
        if owners.is_empty() {
            full_suite_reasons.push(reason);
            continue;
        }
        for pkg in owners {
            record_reader_trigger(ctx, reader, pkg, &reason, full_suite_reasons, pkg_triggers);
        }
    }
}

fn record_reader_trigger(
    ctx: &CargoTriggerContext<'_>,
    reader: &Path,
    pkg: PathBuf,
    reason: &str,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) {
    let configured = &ctx.view.configured_packages;
    let listed = configured.is_empty() || configured.contains(&pkg);
    if is_pkg_tests_file(Some(&pkg), reader) {
        if listed {
            record_pkg_trigger(pkg_triggers, pkg.clone(), reason.to_string(), vec![pkg]);
        }
        return;
    }
    let deps = ctx.facts.workspace_deps.transitive_dependents(&pkg);
    if listed {
        record_pkg_trigger(pkg_triggers, pkg, reason.to_string(), deps);
    } else if ctx.facts.workspace_deps.dependency_overrides
        || has_binary_in(&ctx.facts.workspace_deps, &deps)
    {
        full_suite_reasons.push(reason.to_string());
    } else if deps.iter().any(|dep| configured.contains(dep)) {
        record_pkg_trigger(pkg_triggers, pkg, reason.to_string(), deps);
    }
}

fn has_binary_in(graph: &WorkspaceDepGraph, deps: &[PathBuf]) -> bool {
    deps.iter()
        .filter_map(|dep| graph.packages.get(dep))
        .any(|meta| meta.has_binary)
}

/// Returns true only when a deleted file lives anywhere under its owning
/// package's `tests/` directory, so downstream workspace crates cannot use it.
pub(in crate::tests::configured_plan) fn deleted_rs_self_only(
    owner: Option<&Path>,
    path: &Path,
) -> bool {
    is_pkg_tests_file(owner, path)
}

fn unfiltered_owner_pkg_dirs(facts: &RustTestFacts, path: &Path) -> Vec<PathBuf> {
    if let Some(owners) = facts.owners_of(path) {
        if !owners.is_empty() {
            return owners.to_vec();
        }
    }
    path.ancestors()
        .skip(1)
        .find(|a| facts.workspace_deps.packages.contains_key(*a))
        .map(|p| vec![p.to_path_buf()])
        .unwrap_or_default()
}

fn is_pkg_tests_file(owner: Option<&Path>, path: &Path) -> bool {
    owner.is_some_and(|pkg| {
        path.strip_prefix(pkg)
            .is_ok_and(|rel| rel.starts_with("tests"))
    })
}
