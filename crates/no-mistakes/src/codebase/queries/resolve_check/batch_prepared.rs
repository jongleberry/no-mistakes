use super::super::{
    classify_prepared, classify_resolution_operations, ignored, module_url_rows,
    unresolved_glob_alias_rows,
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
    batch_report_with_module_mode(root, files, facts, resolution, false)
}

#[doc(hidden)]
pub fn batch_report_with_module_mode(
    root: &std::path::Path,
    files: impl IntoIterator<Item = std::path::PathBuf>,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    resolution: PreparedResolveCheckResolution<'_>,
    forced_node_mode: bool,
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
    let (configs, assignments) = super::selection::group_configs(
        files.iter().map(|file| file.as_path()),
        explicit_tsconfig.map(|config| (config.clone(), forced_node_mode)),
        &normalized_visible,
        root,
        source_store,
    );
    let resolvers: Vec<_> = configs
        .iter()
        .map(|(config, _)| {
            let cache = session.resolver_cache(config, Some(&visible_cache_key));
            ImportResolver::new_in_session_with_cache(config, Some(visible), cache, session)
        })
        .collect();
    let rows = files
        .par_iter()
        .zip(assignments)
        .map(|(file, index)| {
            let file_facts = facts
                .get(file)
                .ok_or_else(|| anyhow::anyhow!("missing prepared facts for {}", file.display()))?;
            if let Some(error) = &file_facts.operational_error {
                anyhow::bail!("{error}");
            }
            if file_facts.fatal_parse_error {
                let error = file_facts
                    .parse_error
                    .as_deref()
                    .unwrap_or("parser panicked without a diagnostic");
                let file = super::super::super::shared::rel_str(file, root);
                anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(file, error));
            }
            let resolver = &resolvers[index];
            let mut rows = Vec::new();
            for imp in &file_facts.imports {
                rows.extend(classify_resolution_operations(imp, |operation| {
                    classify_prepared(
                        operation,
                        file,
                        root,
                        resolver,
                        workspace,
                        visible,
                        configs[index].1,
                    )
                }));
            }
            rows.extend(unresolved_glob_alias_rows(
                &file_facts.namespaces.import_meta_globs,
                resolver,
            ));
            rows.extend(module_url_rows(
                &file_facts.resource_calls,
                file,
                root,
                visible,
                |call| module_url_candidates(call, file, resolver, workspace),
            ));
            Ok((super::super::super::shared::rel_str(file, root), rows))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut results = ignored::file_reports(root, rows)?;
    results.sort_by(|left, right| left.file.cmp(&right.file));
    Ok(batch_report(results))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "batch_prepared/tests.rs"]
mod tests;
