use super::{CheckFactPlan, CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_source::{FileIdMap, FileInventory, SourceStore};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn request_sources(
    files: &[PathBuf],
    graph_files: &[PathBuf],
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
) -> Arc<SourceStore> {
    let mut paths = files.to_vec();
    paths.extend(plan.production_import_paths.iter().cloned());
    paths.extend(graph_files.iter().cloned());
    paths.extend(
        plan.graph_context
            .visible_files
            .iter()
            .flat_map(|files| files.iter().cloned()),
    );
    if let Some(configs) = &plan.integration_runner_configs {
        paths.extend(configs.paths().cloned());
    }
    if let Some(playwright) = playwright {
        paths.extend(playwright.paths().chain(playwright.flow_tests()).cloned());
        paths.extend(playwright.source_files().iter().cloned());
        paths.extend(playwright.config_files().iter().cloned());
    }
    Arc::new(SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&paths)),
        crate::diagnostics::current(),
    ))
}

pub(super) fn uncollected_files(
    files: &[PathBuf],
    facts: &FileIdMap<CheckFileFacts>,
    helper_paths: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| {
            !facts.contains_key(path)
                && !helper_paths.contains(&crate::codebase::ts_resolver::normalize_path(path))
        })
        .cloned()
        .collect()
}

pub(super) fn extend_missing_helper_facts(
    facts: &mut FileIdMap<CheckFileFacts>,
    helpers: FileIdMap<CheckFileFacts>,
) {
    for (path, helper) in helpers {
        // A strict runner failure is only a placeholder. The union collector
        // may already provide recovered imports, exports, and symbols here.
        if helper.fact_extraction_panicked || !facts.contains_key(&path) {
            facts.insert(path, helper);
        }
    }
}

pub(crate) fn collect_fact_map_with_sources(
    session: super::FactRequest<'_>,
    root: &Path,
    files: &[PathBuf],
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    sources: &SourceStore,
) -> FileIdMap<CheckFileFacts> {
    let collected =
        collect_fact_entries_with_sources(session, root, files, plan, playwright, sources);
    no_mistakes_ts_facts::hooks::record_work("check.fact_maps", 1);
    FileIdMap::from_iter_with_inventory(collected, Arc::clone(sources.inventory()))
}

pub(super) fn insert_playwright_facts(
    session: super::FactRequest<'_>,
    root: &Path,
    files: &[PathBuf],
    plan: &CheckFactPlan,
    playwright: &PlaywrightFactPlan,
    sources: &SourceStore,
    facts: &mut FileIdMap<CheckFileFacts>,
) {
    // Each import wave can contain just one helper. A temporary FileIdMap
    // would allocate and scan a slot for every repository file on every wave.
    let entries =
        collect_fact_entries_with_sources(session, root, files, plan, Some(playwright), sources);
    for (path, entry) in entries {
        facts.insert(path, entry);
    }
}

pub(super) fn collect_fact_entries_with_sources(
    session: super::FactRequest<'_>,
    root: &Path,
    files: &[PathBuf],
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    sources: &SourceStore,
) -> Vec<(PathBuf, CheckFileFacts)> {
    let files =
        crate::codebase::ts_source::deduplicate_analysis_paths(files.iter().filter(|path| {
            is_indexable(path)
                || plan.production_import_paths.contains(*path)
                || plan.has_lint_suppression_path(path)
                || plan.has_native_boundary_path(path)
                || (plan.storybook && super::is_mdx_file(path))
        }));
    let cache = crate::ast::current_request_parse_cache().filter(|cache| cache.entry_count() > 0);
    let (cached, files): (Vec<_>, Vec<_>) = match cache {
        Some(cache) => files
            .into_iter()
            .partition(|path| cache.contains_path(path)),
        None => (Vec::new(), files),
    };
    // OXC programs stay on their preparing thread; only uncached sources enter Rayon.
    let mut collected: Vec<_> = cached
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter_map(|path| {
            super::file::collect_file_facts_with_request(
                session, root, path, plan, playwright, sources, true,
            )
            .map(|facts| (path.clone(), facts))
        })
        .collect();
    for path in &cached {
        crate::ast::evict_request_parse_cache_path(path);
    }
    let observer = crate::diagnostics::current();
    let parallel: Vec<(PathBuf, CheckFileFacts)> = files
        .par_iter()
        .map(|path| {
            crate::diagnostics::with_observer(observer.clone(), || {
                crate::invocation::check_timeout().ok().map(|()| {
                    super::file::collect_file_facts_with_request(
                        session, root, path, plan, playwright, sources, false,
                    )
                    .map(|facts| (path.clone(), facts))
                })
            })
        })
        .while_some()
        .flatten()
        .collect();
    collected.extend(parallel);
    collected
}

pub(super) fn collect_fact_map_sequential_with_sources(
    session: super::FactRequest<'_>,
    root: &Path,
    files: &[PathBuf],
    plan: &CheckFactPlan,
    playwright: Option<&PlaywrightFactPlan>,
    sources: &SourceStore,
) -> FileIdMap<CheckFileFacts> {
    let files =
        crate::codebase::ts_source::deduplicate_analysis_paths(files.iter().filter(|path| {
            is_indexable(path)
                || plan.production_import_paths.contains(*path)
                || plan.has_lint_suppression_path(path)
                || plan.has_native_boundary_path(path)
                || (plan.storybook && super::is_mdx_file(path))
        }));
    let collected: Vec<(PathBuf, CheckFileFacts)> = files
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter_map(|path| {
            super::file::collect_file_facts_with_request(
                session, root, path, plan, playwright, sources, true,
            )
            .map(|facts| (path.clone(), facts))
        })
        .collect();
    for path in &files {
        crate::ast::evict_request_parse_cache_path(path);
    }
    FileIdMap::from_iter_with_inventory(collected, Arc::clone(sources.inventory()))
}

pub(crate) fn graph_only_files(files: &[PathBuf], graph_files: &[PathBuf]) -> Vec<PathBuf> {
    if graph_files.is_empty() {
        return Vec::new();
    }
    let scoped: BTreeSet<&PathBuf> = files.iter().collect();
    graph_files
        .iter()
        .filter(|path| !scoped.contains(path))
        .cloned()
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
