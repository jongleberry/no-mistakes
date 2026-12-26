use super::super::cargo_plan_classify::{owner_pkg_dir, record_pkg_trigger, CargoTriggerContext};
use crate::tests::changed_files::ChangedFiles;
use crate::tests::plan::relative_path;
use std::collections::{BTreeMap, HashSet};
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
/// include a deleted file via `include_str!`, `include_bytes!`, or `include!`.
pub(in crate::tests::configured_plan) fn classify_deleted_include(
    ctx: &CargoTriggerContext<'_>,
    path: &Path,
    rel: &str,
    full_suite_reasons: &mut Vec<String>,
    pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
) -> bool {
    let Some(readers) = ctx.facts.missing_include_readers.get(path) else {
        return false;
    };
    let mut sorted: Vec<&PathBuf> = readers.iter().collect();
    sorted.sort();
    for reader in sorted {
        let reader_rel = relative_path(ctx.root, reader);
        let reason = format!("`{rel}` was deleted while still included by `{reader_rel}`");
        match owner_pkg_dir(ctx.facts, ctx.view, reader) {
            Some(pkg) => {
                let list = if is_pkg_tests_file(Some(&pkg), reader) {
                    vec![pkg.clone()]
                } else {
                    ctx.facts.workspace_deps.transitive_dependents(&pkg)
                };
                record_pkg_trigger(pkg_triggers, pkg, reason, list);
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

fn is_pkg_tests_file(owner: Option<&Path>, path: &Path) -> bool {
    owner.is_some_and(|pkg| {
        path.strip_prefix(pkg)
            .is_ok_and(|rel| rel.starts_with("tests"))
    })
}
