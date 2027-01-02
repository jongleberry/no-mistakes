use super::super::cargo_plan_classify::{record_pkg_trigger, CargoTriggerContext};
use crate::changed_files::ChangedFiles;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::{
    RustTestFacts, WorkspaceDepGraph,
};
use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
use no_mistakes_core::tests::plan::relative_path;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Combines diff-reported deletions with explicitly named manual paths that
/// are missing on disk yet still known to Git (excluding misspelled/unknown paths).
pub fn cargo_deleted_files(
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

/// Deleted inputs and readers shared by multiple packages have no single
/// module path to trace. Keep each compiling package in fallback scope.
pub fn classify_include_readers(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    rel: &str,
    deleted: bool,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) {
    let Some(neighbors) = ctx.graph.dependents_of_node(&NodeId::file(path)) else {
        return;
    };
    let readers: BTreeSet<&Path> = neighbors
        .iter()
        .filter(|(_, kind)| {
            **kind == EdgeKind::Resource || (deleted && **kind == EdgeKind::RustUse)
        })
        .filter_map(|(neighbor, _)| neighbor.as_file())
        .filter(|reader| {
            deleted
                || ctx
                    .facts
                    .owners_of(reader)
                    .is_some_and(|dirs| dirs.len() > 1)
        })
        .filter(|reader| reader.extension().is_some_and(|ext| ext == "rs"))
        .filter(|reader| !ctx.facts.is_bench_only(reader))
        .collect();
    for reader in readers {
        let reader_rel = relative_path(ctx.root, reader);
        let reason = if deleted {
            format!("`{rel}` was deleted while still included by `{reader_rel}`")
        } else {
            format!("`{rel}` is read by `{reader_rel}`, which several Cargo packages compile")
        };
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

/// Cargo dependencies do not expose a package's `tests/` directory.
/// Other crates can still mount these files with `#[path]` or `include!`.
pub fn deleted_rs_self_only(owner: Option<&Path>, path: &Path) -> bool {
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
