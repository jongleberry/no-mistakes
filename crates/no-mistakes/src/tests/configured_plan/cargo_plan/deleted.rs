use super::super::cargo_plan_classify::{record_pkg_trigger, CargoTriggerContext};
use crate::tests::changed_files::ChangedFiles;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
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

/// Records fallback triggers for packages whose Rust files still statically
/// include a deleted file via `include_str!`, `include_bytes!`, or `include!`,
/// querying canonical `DepGraph` edges and bounding unlisted readers by their
/// configured transitive dependents.
pub(in crate::tests::configured_plan) fn classify_deleted_include(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    rel: &str,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) -> bool {
    let Some(neighbors) = ctx.graph.dependents_of_node(&NodeId::file(path)) else {
        return false;
    };
    let readers: BTreeSet<&Path> = neighbors
        .iter()
        .filter(|(_, kind)| matches!(kind, EdgeKind::Resource | EdgeKind::RustUse))
        .filter_map(|(neighbor, _)| neighbor.as_file())
        .filter(|reader| reader.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    if readers.is_empty() {
        return false;
    }
    let configured = &ctx.view.configured_packages;
    for reader in readers {
        let reader_rel = relative_path(ctx.root, reader);
        let reason = format!("`{rel}` was deleted while still included by `{reader_rel}`");
        match unfiltered_owner_pkg_dir(ctx.facts, reader) {
            Some(pkg) if is_pkg_tests_file(Some(&pkg), reader) => {
                if configured.is_empty() || configured.contains(&pkg) {
                    record_pkg_trigger(pkg_triggers, pkg.clone(), reason, vec![pkg]);
                }
            }
            Some(pkg) => {
                if !configured.is_empty() && ctx.facts.workspace_deps.dependency_overrides {
                    full_suite_reasons.push(reason);
                } else {
                    let deps = ctx.facts.workspace_deps.transitive_dependents(&pkg);
                    if configured.is_empty() || deps.iter().any(|dep| configured.contains(dep)) {
                        record_pkg_trigger(pkg_triggers, pkg, reason, deps);
                    }
                }
            }
            None => full_suite_reasons.push(reason),
        }
    }
    true
}

/// Returns true only when a deleted file lives directly under its owning
/// package's `tests/` directory, so downstream workspace crates cannot use it.
pub(in crate::tests::configured_plan) fn deleted_rs_self_only(
    owner: Option<&Path>,
    path: &Path,
) -> bool {
    is_pkg_tests_file(owner, path)
}

fn unfiltered_owner_pkg_dir(facts: &RustTestFacts, path: &Path) -> Option<PathBuf> {
    facts.owner(path).map(Path::to_path_buf).or_else(|| {
        path.ancestors()
            .skip(1)
            .find(|a| facts.workspace_deps.packages.contains_key(*a))
            .map(Path::to_path_buf)
    })
}

fn is_pkg_tests_file(owner: Option<&Path>, path: &Path) -> bool {
    owner.is_some_and(|pkg| {
        path.strip_prefix(pkg)
            .is_ok_and(|rel| rel.starts_with("tests"))
    })
}
