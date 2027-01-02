//! An import of a file that Git ignores is not a missing import.

use super::{ImportRow, ResolveCheckReport, ResolveCheckWarning, Status};
use crate::codebase::dependencies::extract::{is_indexable, ImportKind};
use crate::codebase::generated_sources::DeclaredOutputs;
use crate::codebase::ts_resolver::{
    declaration_sibling, is_declaration_path, ImportResolver, VisiblePathLookup,
};
use anyhow::Result;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

mod git;

/// The ignored file behind a row, and the ignore rule that Git reports for it.
#[derive(Serialize, Clone)]
pub(super) struct IgnoredBy {
    pub(super) path: String,
    pub(super) source: String,
    pub(super) line: u32,
    pub(super) pattern: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IgnoredCandidate {
    Existing,
    Declared,
}

/// The files that would have satisfied the emitted load and that Git might be
/// hiding: existing files and declaration siblings first, then declared
/// `generatedSources[].outputs` candidates with an extension, then extensionless
/// ones. Each group keeps resolver order.
#[expect(clippy::too_many_arguments, reason = "borrowed resolve-check inputs")]
pub(super) fn import_candidates(
    resolver: &ImportResolver,
    (specifier, operation, conditions): (&str, ImportKind, &[String]),
    erased: bool,
    importing_file: &Path,
    root: &Path,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
    declared_outputs: &DeclaredOutputs,
) -> Vec<PathBuf> {
    let mut loadable = Vec::new();
    resolver.visit_unresolved_candidates(
        specifier,
        importing_file,
        workspace,
        visible,
        (operation, conditions),
        |candidate| {
            if erased || !is_declaration_path(candidate) {
                loadable.push(candidate.to_path_buf());
            }
        },
    );
    ordered_ignored_candidates(loadable, root, visible, declared_outputs)
}

/// A rule alone proves nothing, or a typo that matches `*.js` would pass. The
/// file must be there, a fresh checkout must still have its declaration, or it
/// must match a declared `generatedSources[].outputs` pattern.
fn classify_ignored_candidate(
    candidate: &Path,
    root: &Path,
    visible: &dyn VisiblePathLookup,
    declared_outputs: &DeclaredOutputs,
) -> Option<IgnoredCandidate> {
    let relative = candidate.strip_prefix(root).ok()?;
    if !in_root_repository(root, relative) {
        return None;
    }
    if candidate.is_file()
        || declaration_sibling(candidate)
            .is_some_and(|declaration| visible.contains_visible(&declaration))
    {
        Some(IgnoredCandidate::Existing)
    } else if declared_outputs.matches(root, candidate)
        && !candidate.parent().is_some_and(is_indexable)
        && !candidate
            .file_stem()
            .map(Path::new)
            .is_some_and(is_indexable)
    {
        Some(IgnoredCandidate::Declared)
    } else {
        None
    }
}

pub(super) fn ordered_ignored_candidates(
    paths: impl IntoIterator<Item = PathBuf>,
    root: &Path,
    visible: &dyn VisiblePathLookup,
    declared_outputs: &DeclaredOutputs,
) -> Vec<PathBuf> {
    let mut existing = Vec::new();
    let mut declared = Vec::new();
    let mut declared_extensionless = Vec::new();
    for candidate in paths {
        match classify_ignored_candidate(&candidate, root, visible, declared_outputs) {
            Some(IgnoredCandidate::Existing) => existing.push(candidate),
            Some(IgnoredCandidate::Declared) if candidate.extension().is_some() => {
                declared.push(candidate);
            }
            Some(IgnoredCandidate::Declared) => declared_extensionless.push(candidate),
            None => {}
        }
    }
    existing.extend(declared);
    existing.extend(declared_extensionless);
    existing
}

/// Git rejects the whole request for one path behind a symlink or inside a
/// submodule, so those never reach it.
fn in_root_repository(root: &Path, relative: &Path) -> bool {
    let mut directory = root.to_path_buf();
    relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .all(|component| {
            directory.push(component);
            !directory.is_symlink() && !directory.join(".git").exists()
        })
}

/// `candidate` as Git reads it from `root`. The `./` keeps a name that starts
/// with `:` from reading as pathspec magic.
fn git_path(root: &Path, candidate: &Path) -> Vec<u8> {
    let mut path = b".".to_vec();
    let relative = candidate.strip_prefix(root).unwrap_or(candidate);
    for component in relative.components().map(Component::as_os_str) {
        path.push(b'/');
        path.extend_from_slice(component.as_encoded_bytes());
    }
    path
}

/// Turn each file's rows into its report. Git is asked once for all files, and
/// only when some row has a candidate.
pub(super) fn file_reports(
    root: &Path,
    mut files: Vec<(String, Vec<ImportRow>, Vec<ResolveCheckWarning>)>,
) -> Result<Vec<ResolveCheckReport>> {
    let paths = files
        .iter()
        .flat_map(|(_, rows, _)| rows)
        .flat_map(|row| &row.candidates)
        .map(|candidate| git_path(root, candidate))
        .collect::<std::collections::BTreeSet<_>>();
    let rules = git::ignore_rules(root, &paths)?;
    for row in files.iter_mut().flat_map(|(_, rows, _)| rows) {
        let ignored = row.candidates.iter().find_map(|candidate| {
            let rule = rules.get(&git_path(root, candidate))?;
            Some(IgnoredBy {
                path: super::super::shared::rel_str(candidate, root),
                source: rule.source.clone(),
                line: rule.line,
                pattern: rule.pattern.clone(),
            })
        });
        if ignored.is_some() {
            row.status = Status::Ignored;
            if row.compiler_target == Some(None) {
                row.compiler_target = None;
            }
            row.ignored_by = ignored;
        }
    }
    Ok(files
        .into_iter()
        .map(|(file, imports, mut warnings)| {
            warnings.sort();
            warnings.dedup();
            let unresolved: Vec<String> = imports
                .iter()
                .filter(|row| row.status == Status::Unresolved)
                .map(|row| row.specifier.clone())
                .collect();
            ResolveCheckReport {
                file,
                all_resolve: unresolved.is_empty(),
                imports,
                unresolved,
                warnings,
            }
        })
        .collect())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
