use super::super::{ignored, import_rows, module_url_rows, unresolved_glob_alias_rows, Importer};
use super::{batch_report, BatchResolveCheckReport};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_resolver::{module_url_candidates, ImportResolver, VisiblePathLookup};
use anyhow::Result;
use rayon::prelude::*;

/// Borrow the resolver projection and ownership already prepared by the caller.
pub struct PreparedResolveCheckResolution<'a> {
    pub visible: &'a dyn VisiblePathLookup,
    pub source_store: &'a crate::codebase::ts_source::SourceStore,
    pub explicit_tsconfig: Option<&'a std::path::Path>,
    pub session: &'a crate::codebase::analysis_session::AnalysisSession,
    pub workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    pub generated_sources: &'a [crate::config::v2::schema::GeneratedSourceConfig],
}

/// Resolve checks for a file closure whose imports were already collected by
/// `analyzeProject`. Ordinary runs perform no source discovery or parsing;
/// only a missing installed-package subpath walks and parses the importing
/// tsconfig's ambient module sources through `source_store`.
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
        generated_sources,
    } = resolution;
    let declared_outputs =
        crate::codebase::generated_sources::DeclaredOutputs::from_declarations(generated_sources);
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
    // The traversal has already prepared the query projection. Keep the
    // ordinary inventory for config ownership and non-import checks.
    let linked = source_store
        .query_links
        .get()
        .filter(|inputs| !inputs.links.is_empty())
        .map(|inputs| inputs.resolver_scope(session.prepared_visible(visible)));
    let resolution_visible = linked.as_deref().unwrap_or(visible);
    let resolver_caches = dashmap::DashMap::new();
    let configs = super::import_configs(
        root,
        session,
        explicit_tsconfig,
        files.iter().map(|file| file.as_path()),
        &normalized_visible,
    )?;
    let ambient = super::super::classification::AmbientModulesCache::default();
    let rows = files
        .par_iter()
        .zip(configs)
        .map(|(file, selected)| {
            let (tsconfig, emit, conditions, root_dirs, suffixes) = selected.resolution;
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
            let mode = emit.resolution_mode();
            let resolver_cache = resolver_caches
                .entry((tsconfig.clone(), mode.map(str::to_owned)))
                .or_insert_with(|| {
                    session.resolver_cache_for_mode(&tsconfig, Some(resolution_visible), mode)
                })
                .clone();
            let resolver = ImportResolver::new_in_session_with_cache(
                &tsconfig,
                Some(resolution_visible),
                resolver_cache,
                session,
                mode,
            )
            .with_custom_conditions(&conditions)
            .with_module_suffix_list(suffixes);
            let importer = Importer {
                file,
                tsconfig_path: selected.tsconfig_path.as_deref(),
                root,
                emit: &emit,
                role_emit: &selected.roles,
                root_dirs: &root_dirs,
                facts: file_facts,
                sources: source_store,
                ambient: &ambient,
                declared_outputs: &declared_outputs,
            };
            let (mut rows, warnings) =
                import_rows(importer, &resolver, workspace, resolution_visible);
            rows.extend(unresolved_glob_alias_rows(
                &file_facts.namespaces.import_meta_globs,
                &resolver,
            ));
            rows.extend(module_url_rows(
                &file_facts.resource_calls,
                file,
                root,
                visible,
                &declared_outputs,
                |call| module_url_candidates(call, file, &resolver, workspace),
            ));
            Ok((
                super::super::super::shared::rel_str(file, root),
                rows,
                warnings,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut results = ignored::file_reports(root, rows)?;
    results.sort_by(|left, right| left.file.cmp(&right.file));
    Ok(batch_report(results))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "batch_prepared/tests.rs"]
mod tests;
