use super::{
    ignored, import_rows, module_url_rows, unresolved_glob_alias_rows, ImportRow, Importer,
    ResolveCheckArgs, ResolveCheckReport, ResolveCheckWarning, Status,
};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::queries::render::Report;
use crate::codebase::ts_resolver::{module_url_candidates, ImportResolver};
use anyhow::Result;
mod emit;
use emit::import_configs;
use rayon::prelude::*;
use serde::Serialize;
use std::process::ExitCode;

/// The additive batch response. A one-file request retains the historical
/// `ResolveCheckReport` shape so existing CLI and Node consumers do not need
/// to special-case their single-file calls.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchResolveCheckReport {
    all_resolve: bool,
    unresolved_files: Vec<String>,
    results: Vec<ResolveCheckReport>,
}

fn compute_target(
    target: &super::super::shared::Target,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    config: &emit::ImportConfig,
    resolution_visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    resolver: &ImportResolver<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    ambient: &super::classification::AmbientModulesCache,
) -> Result<(String, Vec<ImportRow>, Vec<ResolveCheckWarning>)> {
    let importer = Importer {
        file: &target.abs_file,
        tsconfig_path: config.tsconfig_path.as_deref(),
        root: &target.root,
        facts,
        emit: &config.resolution.1,
        role_emit: &config.roles,
        root_dirs: &config.resolution.3,
        sources: &target.sources,
        ambient,
    };
    let (mut rows, warnings) = import_rows(importer, resolver, workspace, resolution_visible);
    rows.extend(unresolved_glob_alias_rows(
        &facts.namespaces.import_meta_globs,
        resolver,
    ));
    rows.extend(module_url_rows(
        &facts.resource_calls,
        &target.abs_file,
        &target.root,
        target.visible_files(),
        |call| module_url_candidates(call, &target.abs_file, resolver, workspace),
    ));
    let file = super::super::shared::rel_str(&target.abs_file, &target.root);
    Ok((file, rows, warnings))
}

fn target_imports<'a>(
    target: &super::super::shared::Target,
    facts: &'a crate::codebase::ts_source::facts::TsFactMap,
) -> Result<&'a crate::codebase::ts_source::facts::TsFileFacts> {
    let facts = facts
        .get(&target.abs_file)
        .ok_or_else(|| anyhow::anyhow!("missing facts for {}", target.abs_file.display()))?;
    if let Some(error) = &facts.operational_error {
        anyhow::bail!("{error}");
    }
    if facts.fatal_parse_error {
        let error = facts
            .parse_error
            .as_deref()
            .unwrap_or("parser panicked without a diagnostic");
        let file = super::super::shared::rel_str(&target.abs_file, &target.root);
        anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(file, error));
    }
    Ok(facts)
}

/// Collect the union import demand once, then classify independent inputs in
/// parallel against their nearest (or explicit) tsconfig. Role labels use the
/// owning config. Recovered parser facts retain imports from syntactically
/// malformed files just as they do in project-wide analysis.
pub(super) fn compute_many(args: &ResolveCheckArgs) -> Result<Vec<ResolveCheckReport>> {
    let targets = super::super::shared::resolve_targets(
        &args.files,
        args.root.as_deref(),
        args.tsconfig.as_deref(),
    );
    let targets = targets?;
    // `resolve_targets` rejects an empty request before preparing its session.
    // Indexing here keeps that boundary invariant explicit and avoids a second,
    // unreachable empty-batch branch in the analysis layer.
    targets[0].validate_explicit_tsconfig()?;
    for target in &targets {
        anyhow::ensure!(
            is_indexable(&target.abs_file),
            "unsupported JavaScript/TypeScript file: {}",
            target.abs_file.display()
        );
    }
    let facts = super::super::reverse::collect_target_import_facts(&targets[0], &targets);
    let workspace = targets[0].session.workspace(&targets[0].root);
    let first = &targets[0];
    use crate::codebase::ts_resolver::VisiblePathLookup;
    use std::sync::Arc;
    let ordinary = first.session.prepared_visible(first.visible_scope());
    let visible: Arc<dyn VisiblePathLookup> = match first.query_links()? {
        Some(inputs) => inputs.resolver_scope(ordinary),
        None => ordinary,
    };
    let configs = import_configs(
        &first.root,
        &first.session,
        args.tsconfig.as_deref(),
        targets.iter().map(|target| target.abs_file.as_path()),
        first.visible_files(),
    )?;
    let mut policies = crate::fx::fx_map();
    let mut resolvers = Vec::new();
    let mut assignments = Vec::new();
    for selected in &configs {
        let (config, emit, conditions, _, suffixes) = &selected.resolution;
        let mode = emit.resolution_mode();
        let index = *policies
            .entry((config, mode, conditions, suffixes))
            .or_insert_with(|| {
                let cache =
                    first
                        .session
                        .resolver_cache_for_mode(config, Some(visible.as_ref()), mode);
                resolvers.push(
                    ImportResolver::new_in_session_with_cache(
                        config,
                        Some(visible.as_ref()),
                        cache,
                        &first.session,
                        mode,
                    )
                    .with_custom_conditions(conditions)
                    .with_module_suffix_list(suffixes.clone()),
                );
                resolvers.len() - 1
            });
        assignments.push((index, selected));
    }
    let ambient = super::classification::AmbientModulesCache::default();
    let rows = targets
        .par_iter()
        .zip(assignments)
        .map(|(target, (index, selected))| {
            compute_target(
                target,
                target_imports(target, &facts)?,
                selected,
                visible.as_ref(),
                &resolvers[index],
                &workspace,
                &ambient,
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let mut reports = ignored::file_reports(&first.root, rows)?;
    reports.sort_by(|left, right| left.file.cmp(&right.file));
    Ok(reports)
}

pub(super) fn batch_report(results: Vec<ResolveCheckReport>) -> BatchResolveCheckReport {
    let unresolved_files: Vec<String> = results
        .iter()
        .filter(|result| !result.all_resolve)
        .map(|result| result.file.clone())
        .collect();
    BatchResolveCheckReport {
        all_resolve: unresolved_files.is_empty(),
        unresolved_files,
        results,
    }
}

#[path = "batch_prepared.rs"]
mod prepared;
pub use prepared::{batch_report_from_prepared_facts, PreparedResolveCheckResolution};

impl BatchResolveCheckReport {
    pub(super) fn exit_code(&self) -> ExitCode {
        if self.all_resolve {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

mod render;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
