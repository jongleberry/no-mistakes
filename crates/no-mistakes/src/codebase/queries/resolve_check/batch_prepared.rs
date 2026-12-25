use super::super::{
    classify, classify_resolution_operations, module_url_rows, unresolved_glob_alias_rows,
    Importer, ResolveCheckReport, Status,
};
use super::{batch_report, BatchResolveCheckReport};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_resolver::{module_url_candidates, ImportResolver, VisiblePathLookup};
use anyhow::Result;
use rayon::prelude::*;

/// Borrow the resolver projection and ownership already prepared by the caller.
pub struct PreparedResolveCheckResolution<'a> {
    pub visible: &'a dyn VisiblePathLookup,
    pub source_store: &'a crate::codebase::ts_source::SourceStore,
    pub explicit_tsconfig: Option<&'a crate::codebase::ts_resolver::TsConfig>,
    pub session: &'a crate::codebase::analysis_session::AnalysisSession,
    pub workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
}

/// Resolve checks for a file closure whose imports were already collected by
/// `analyzeProject`. No source discovery or parsing occurs on this path.
pub fn batch_report_from_prepared_facts(
    root: &std::path::Path,
    files: impl IntoIterator<Item = std::path::PathBuf>,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    resolution: PreparedResolveCheckResolution<'_>,
) -> Result<BatchResolveCheckReport> {
    let PreparedResolveCheckResolution {
        visible,
        source_store,
        explicit_tsconfig,
        session,
        workspace,
    } = resolution;
    let mut files: Vec<_> = files
        .into_iter()
        .filter(|path| is_indexable(path))
        .collect();
    files.sort();
    files.dedup();
    let visible_cache_key = visible.visible_cache_key();
    let normalized_visible = visible_cache_key
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let resolver_caches = dashmap::DashMap::new();
    let mut results = files
        .par_iter()
        .map(|file| {
            let file_facts = facts
                .get(file)
                .ok_or_else(|| anyhow::anyhow!("missing prepared facts for {}", file.display()))?;
            if let Some(error) = &file_facts.operational_error {
                anyhow::bail!("{error}");
            }
            if file_facts.fatal_parse_error {
                anyhow::bail!(
                    "failed to parse {}: {}",
                    file.display(),
                    file_facts
                        .parse_error
                        .as_deref()
                        .unwrap_or("parser panicked without a diagnostic")
                );
            }
            // The derived check keeps the same nearest-config selection as a
            // standalone resolve check so both report one import identically.
            let tsconfig = match explicit_tsconfig {
                Some(config) => config.clone(),
                None => crate::codebase::ts_resolver::resolve_tsconfig_from_normalized_visible_and_sources(
                    None,
                    file,
                    &normalized_visible,
                    source_store,
                )
                .unwrap_or_else(|_| crate::codebase::ts_resolver::TsConfig {
                    dir: root.to_path_buf(),
                    paths: Vec::new(),
                    paths_dir: root.to_path_buf(),
                    base_url: None,
                }),
            };
            let resolver_cache = resolver_caches
                .entry(tsconfig.clone())
                .or_insert_with(|| session.resolver_cache(&tsconfig, Some(&visible_cache_key)))
                .clone();
            let resolver = ImportResolver::new_in_session_with_cache(
                &tsconfig,
                Some(visible),
                resolver_cache,
                session,
            );
            let importer = Importer {
                file,
                root,
                facts: file_facts,
                sources: source_store,
            };
            let mut rows = Vec::new();
            for imp in &file_facts.imports {
                rows.extend(classify_resolution_operations(imp, |operation| {
                    classify(operation, importer, &resolver, workspace, visible)
                }));
            }
            rows.extend(unresolved_glob_alias_rows(
                &file_facts.namespaces.import_meta_globs,
                &resolver,
            ));
            rows.extend(module_url_rows(
                &file_facts.resource_calls,
                file,
                root,
                visible,
                |call| module_url_candidates(call, file, &resolver, workspace),
            ));
            let imports = rows;
            let unresolved: Vec<String> = imports
                .iter()
                .filter(|row| row.status == Status::Unresolved)
                .map(|row| row.specifier.clone())
                .collect();
            Ok(ResolveCheckReport {
                file: super::super::super::shared::rel_str(file, root),
                all_resolve: unresolved.is_empty(),
                imports,
                unresolved,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    results.sort_by(|left, right| left.file.cmp(&right.file));
    Ok(batch_report(results))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "batch_prepared/tests.rs"]
mod tests;
