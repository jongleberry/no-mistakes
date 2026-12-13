use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::{
    vitest_import_calls, GraphFiles, TsFactLookup, VitestReceiver,
};
use crate::codebase::ts_resolver::{normalize_path, ImportClassification, ScopedImportResolver};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::fx::PathSet;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn frontier_facts_complete(frontier: &[PathBuf], facts: &dyn TsFactLookup) -> bool {
    frontier.iter().all(|path| {
        facts
            .get_ts_facts(path)
            .is_some_and(|facts| facts.operational_error.is_none())
    })
}

pub(super) struct ClosureScope<'a> {
    pub(super) resolver: &'a ScopedImportResolver<'a>,
    pub(super) workspace: &'a IndexedWorkspaceMap,
    pub(super) lookup: &'a GraphFiles,
    pub(super) explicit_set: &'a PathSet,
    pub(super) excluded_configs: &'a HashSet<PathBuf>,
}

#[derive(Default)]
pub(super) struct ClosureFiles {
    pub(super) included: PathSet,
    pub(super) paths: Vec<PathBuf>,
    pub(super) added_count: usize,
}

pub(super) fn advance_frontier<'a>(
    frontier: &[PathBuf],
    facts_for: impl Fn(&PathBuf) -> Option<&'a TsFileFacts> + Sync,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
) -> Vec<PathBuf> {
    let mut next = Vec::new();
    let per_file: Vec<Vec<PathBuf>> = frontier
        .par_iter()
        .map(|path| {
            facts_for(path).map_or_else(Vec::new, |file_facts| {
                extract_resolved_targets(
                    path,
                    file_facts,
                    scope.resolver,
                    scope.workspace,
                    scope.lookup,
                )
            })
        })
        .collect();
    admit_targets(per_file.into_iter().flatten(), scope, files, &mut next);
    if next.is_empty() {
        // Both sides of a call can arrive in different import waves. Project
        // only after ordinary imports close, then admit new origins as usual.
        let resolve = |path: &Path, source: &str| {
            let import =
                scope
                    .resolver
                    .classify_import(source, path, scope.workspace, scope.lookup);
            import
                .resolver_path()
                .or_else(|| import.workspace_path())
                .and_then(|target| scope.lookup.visible_path(target))
                .map(Path::to_owned)
        };
        let injected = crate::codebase::dependencies::graph::injected_dependencies(
            files
                .paths
                .iter()
                .filter_map(|path| Some((path.as_path(), facts_for(path)?))),
            resolve,
            resolve,
        );
        admit_targets(
            injected.into_iter().map(|(_, target)| target),
            scope,
            files,
            &mut next,
        );
    }
    crate::codebase::ts_source::sort_os_str_paths(&mut next);
    next.dedup();
    next
}

fn admit_targets(
    targets: impl Iterator<Item = PathBuf>,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    next: &mut Vec<PathBuf>,
) {
    for target in targets {
        if files.included.insert(target.clone()) {
            files.paths.push(target.clone());
            files.added_count += 1;
            if is_indexable(&target)
                && (scope.explicit_set.contains(&target)
                    || !scope.excluded_configs.contains(&target))
            {
                next.push(target);
            }
        }
    }
}

pub(super) fn initial_frontier(
    seed_files: &[PathBuf],
    explicit_set: &PathSet,
    excluded_configs: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let mut frontier: Vec<PathBuf> = seed_files
        .iter()
        .filter(|path| {
            is_indexable(path)
                && (explicit_set.contains(*path) || !excluded_configs.contains(*path))
        })
        .cloned()
        .collect();
    crate::codebase::ts_source::sort_os_str_paths(&mut frontier);
    frontier.dedup();
    frontier
}

pub(super) fn extract_resolved_targets(
    path: &Path,
    facts: &TsFileFacts,
    resolver: &ScopedImportResolver<'_>,
    workspace: &IndexedWorkspaceMap,
    lookup: &GraphFiles,
) -> Vec<PathBuf> {
    let mut targets = Vec::new();
    let mut resolve_import = |imp: &crate::codebase::dependencies::extract::ExtractedImport| {
        if imp.computed {
            return;
        }
        let classification =
            resolver.classify_import(&imp.specifier, path, workspace, lookup, imp.kind);
        push_classification_targets(&classification, lookup, &mut targets);
        if imp.specifier.starts_with('.') || imp.specifier.starts_with('/') {
            if let Some(resolved) = resolver
                .resolve(&imp.specifier, path)
                .and_then(|target| lookup.visible_path(&target))
            {
                targets.push(resolved.to_path_buf());
            } else if let Some(asset) = existing_relative_asset(path, &imp.specifier)
                .and_then(|target| lookup.visible_path(&target))
            {
                targets.push(asset.to_path_buf());
            }
        }
    };
    for extracted in &facts.imports {
        resolve_import(extracted);
        if let Some(type_import) = extracted.mixed_type_operation() {
            resolve_import(&type_import);
        }
    }
    for call in vitest_import_calls(facts) {
        if call.computed || call.receiver != VitestReceiver::Direct {
            continue;
        }
        let classification = resolver.classify_import(
            call.specifier,
            path,
            workspace,
            lookup,
            crate::codebase::dependencies::extract::ImportKind::Dynamic,
        );
        push_classification_targets(&classification, lookup, &mut targets);
    }
    targets
}

fn push_classification_targets(
    classification: &ImportClassification,
    lookup: &GraphFiles,
    targets: &mut Vec<PathBuf>,
) {
    for candidate in [
        classification.resolver_path(),
        classification.preferred_path(),
        classification.workspace_path(),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(visible) = lookup.visible_path(candidate) {
            targets.push(visible.to_path_buf());
        }
    }
}

fn existing_relative_asset(importer: &Path, specifier: &str) -> Option<PathBuf> {
    let path_part = specifier.split(['?', '#']).next().unwrap_or(specifier);
    if !(path_part.starts_with("./") || path_part.starts_with("../")) {
        return None;
    }
    let candidate = normalize_path(&importer.parent()?.join(path_part));
    (!is_indexable(&candidate) && candidate.is_file()).then_some(candidate)
}
