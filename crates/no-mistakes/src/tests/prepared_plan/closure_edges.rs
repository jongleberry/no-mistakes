// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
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

#[expect(
    clippy::too_many_arguments,
    reason = "wave frontier expansion tracks discovery lookup, exclusions, and closure counters in one deterministic pass"
)]
pub(super) fn advance_frontier<'a>(
    frontier: &[PathBuf],
    facts_for: impl Fn(&PathBuf) -> Option<&'a TsFileFacts> + Sync,
    resolver: &ScopedImportResolver<'_>,
    workspace: &IndexedWorkspaceMap,
    lookup: &GraphFiles,
    explicit_set: &PathSet,
    excluded_configs: &HashSet<PathBuf>,
    included_set: &mut PathSet,
    final_files: &mut Vec<PathBuf>,
    closure_count: &mut usize,
) -> Vec<PathBuf> {
    let mut next = Vec::new();
    let per_file: Vec<Vec<PathBuf>> = frontier
        .par_iter()
        .map(|path| {
            facts_for(path).map_or_else(Vec::new, |file_facts| {
                extract_resolved_targets(path, file_facts, resolver, workspace, lookup)
            })
        })
        .collect();
    for target in per_file.into_iter().flatten() {
        if included_set.insert(target.clone()) {
            final_files.push(target.clone());
            *closure_count += 1;
            if is_indexable(&target)
                && (explicit_set.contains(&target) || !excluded_configs.contains(&target))
            {
                next.push(target);
            }
        }
    }
    crate::codebase::ts_source::sort_os_str_paths(&mut next);
    next.dedup();
    next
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
    for imp in &facts.imports {
        if imp.computed {
            continue;
        }
        let classification = resolver.classify_import(&imp.specifier, path, workspace, lookup);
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
    }
    for call in vitest_import_calls(facts) {
        if call.computed || call.receiver != VitestReceiver::Direct {
            continue;
        }
        let classification = resolver.classify_import(call.specifier, path, workspace, lookup);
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
