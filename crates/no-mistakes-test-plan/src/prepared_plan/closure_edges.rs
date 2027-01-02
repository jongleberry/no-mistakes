use no_mistakes_core::codebase::dependencies::extract::{is_indexable, ImportKind};
use no_mistakes_core::codebase::dependencies::graph::{
    module_references, vitest_import_calls, GraphFiles, TsFactLookup, VitestReceiver,
};
use no_mistakes_core::codebase::ts_resolver::{ImportClassification, ImportResolution};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_core::fx::PathSet;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[path = "closure_edges_injected.rs"]
mod injected;
#[path = "closure_edges_paths.rs"]
mod paths;

pub(super) fn frontier_facts_complete(frontier: &[PathBuf], facts: &dyn TsFactLookup) -> bool {
    frontier.iter().all(|path| {
        facts
            .get_ts_facts(path)
            .is_some_and(|facts| facts.operational_error.is_none())
    })
}

use no_mistakes_core::integration_tests::test_config::jest::mapper::BoundMapper;

pub(super) struct ClosureScope<'a> {
    pub(super) session: &'a no_mistakes_core::codebase::analysis_session::AnalysisSession,
    pub(super) jest: Vec<BoundMapper>,
    pub(super) resolver: &'a dyn ImportResolution,
    pub(super) workspace: &'a IndexedWorkspaceMap,
    pub(super) lookup: &'a GraphFiles,
    pub(super) explicit_set: &'a PathSet,
    pub(super) excluded_configs: &'a HashSet<PathBuf>,
    pub(super) emitted_sources: &'a no_mistakes_core::fx::FxHashMap<PathBuf, Vec<PathBuf>>,
}

#[derive(Default)]
pub(super) struct ClosureFiles {
    pub(super) included: PathSet,
    pub(super) paths: Vec<PathBuf>,
    pub(super) added_count: usize,
    pub(super) sender_inputs: usize,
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
                extract_resolved_targets(path, file_facts, scope)
            })
        })
        .collect();
    admit_targets(per_file.into_iter().flatten(), scope, files, &mut next);
    if next.is_empty() {
        injected::admit_injected_frontier(&facts_for, scope, files, &mut next);
    }
    no_mistakes_core::codebase::ts_source::sort_os_str_paths(&mut next);
    next.dedup();
    next
}

#[path = "closure_edges_emitted.rs"]
mod emitted;
pub(super) use emitted::{
    build_final_graph_files_excluding, discovery_playwright_plan, emitted_source_map,
};

fn admit_targets(
    targets: impl Iterator<Item = PathBuf>,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    next: &mut Vec<PathBuf>,
) {
    for target in targets {
        emitted::admit_with_emitted_sources(target, scope, files, next);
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
    no_mistakes_core::codebase::ts_source::sort_os_str_paths(&mut frontier);
    frontier.dedup();
    frontier
}

pub(super) fn extract_resolved_targets(
    path: &Path,
    facts: &TsFileFacts,
    scope: &ClosureScope<'_>,
) -> Vec<PathBuf> {
    let (resolver, workspace, lookup) = (scope.resolver, scope.workspace, scope.lookup);
    let mut targets = Vec::new();
    let classify = |specifier: &str, kind, targets: &mut Vec<PathBuf>| {
        let classification = resolver.classify_import(specifier, path, workspace, lookup, kind);
        push_classification_targets(&classification, lookup, targets);
        // A runtime entry or types fallback can coexist with uncertain declarations.
        targets.extend(workspace.version_candidates(path, specifier));
    };
    let mut resolve_import =
        |imp: &no_mistakes_core::codebase::dependencies::extract::ExtractedImport| {
            if imp.computed {
                return;
            }
            if !scope.jest.is_empty() {
                let load = no_mistakes_core::codebase::ts_resolver::workspace_import_kind(
                    resolver, workspace, path, imp.kind,
                );
                targets.extend(scope.jest.iter().flat_map(|mapper| {
                    lookup.runner_targets(path, mapper, &imp.specifier, load, scope.session)
                }));
            }
            classify(&imp.specifier, imp.kind, &mut targets);
            if imp.specifier.starts_with('.') || imp.specifier.starts_with('/') {
                if let Some(resolved) = resolver
                    .resolve_for_load(&imp.specifier, path, imp.kind)
                    .and_then(|target| lookup.visible_path(&target))
                {
                    targets.push(resolved.to_path_buf());
                } else if let Some(asset) = paths::existing_relative_asset(path, &imp.specifier)
                    .and_then(|target| lookup.visible_path(&target))
                {
                    targets.push(asset.to_path_buf());
                }
            }
        };
    for extracted in module_references(facts).chain(&facts.jsdoc.imports) {
        resolve_import(extracted);
        if let Some(type_import) = extracted.mixed_type_operation() {
            resolve_import(&type_import);
        }
    }
    for call in vitest_import_calls(facts) {
        if call.computed || call.receiver != VitestReceiver::Direct {
            continue;
        }
        classify(call.specifier, ImportKind::Dynamic, &mut targets);
    }
    use no_mistakes_core::codebase::ts_resolver::WorkspaceFallbackResolver;
    let mock_resolver = WorkspaceFallbackResolver::new(resolver, workspace, lookup);
    targets.extend(lookup.manual_mock_targets(facts, |specifier, kind| {
        let load = mock_resolver.emitted_load(path, kind);
        scope
            .jest
            .iter()
            .flat_map(|mapper| lookup.runner_targets(path, mapper, specifier, load, scope.session))
            .chain(mock_resolver.resolve_for_load(specifier, path, kind))
            .collect::<Vec<_>>()
    }));
    targets.extend(paths::module_url_scripts(
        path, facts, resolver, workspace, lookup,
    ));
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
    .chain(classification.possible_paths())
    {
        if let Some(visible) =
            no_mistakes_core::codebase::dependencies::graph::visible_or_escaped_path(
                lookup, None, candidate,
            )
        {
            targets.push(visible);
        }
    }
}
