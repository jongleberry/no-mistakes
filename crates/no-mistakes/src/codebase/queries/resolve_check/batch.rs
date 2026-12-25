use super::{
    classify, classify_resolution_operations, module_url_rows, unresolved_glob_alias_rows,
    ImportRow, Importer, ResolveCheckArgs, ResolveCheckReport, Status,
};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::queries::render::Report;
use crate::codebase::ts_resolver::{module_url_candidates, ImportResolver};
use anyhow::Result;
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
    resolver: &ImportResolver<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> Result<ResolveCheckReport> {
    let importer = Importer {
        file: &target.abs_file,
        root: &target.root,
        facts,
        sources: &target.sources,
    };
    let mut rows = Vec::new();
    for imp in &facts.imports {
        rows.extend(classify_resolution_operations(imp, |operation| {
            classify(
                operation,
                importer,
                resolver,
                workspace,
                target.visible_files(),
            )
        }));
    }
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
    let imports: Vec<ImportRow> = rows;
    let unresolved: Vec<String> = imports
        .iter()
        .filter(|row| row.status == Status::Unresolved)
        .map(|row| row.specifier.clone())
        .collect();
    Ok(ResolveCheckReport {
        file: super::super::shared::rel_str(&target.abs_file, &target.root),
        all_resolve: unresolved.is_empty(),
        imports,
        unresolved,
    })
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
        anyhow::bail!(
            "failed to parse {}: {}",
            target.abs_file.display(),
            facts
                .parse_error
                .as_deref()
                .unwrap_or("parser panicked without a diagnostic")
        );
    }
    Ok(facts)
}

/// Collect the union import demand once, then classify independent inputs in
/// parallel against their nearest (or explicit) tsconfig. The source facts are
/// recovered parser facts, retaining imports from syntactically malformed
/// files exactly like the project-wide analysis pipeline.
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
    let visible = first.session.prepared_visible(first.visible_files());
    let mut policies = crate::fx::fx_map();
    let mut resolvers = Vec::new();
    let mut assignments = Vec::with_capacity(targets.len());
    for target in &targets {
        // Without a config the importer itself defines the fallback directory.
        let key = args
            .tsconfig
            .clone()
            .or_else(|| {
                crate::codebase::ts_resolver::find_tsconfig_from_normalized_visible(
                    &target.abs_file,
                    first.visible_files(),
                )
            })
            .unwrap_or_else(|| target.abs_file.clone());
        let index = *policies.entry(key).or_insert_with(|| {
            resolvers.push(target.tsconfig().map(|config| {
                ImportResolver::new_in_session(config, Some(visible.as_ref()), &first.session)
            }));
            resolvers.len() - 1
        });
        assignments.push(index);
    }
    let resolvers = resolvers.into_iter().collect::<Result<Vec<_>>>()?;
    let mut reports = targets
        .par_iter()
        .zip(assignments)
        .map(|(target, index)| {
            compute_target(
                target,
                target_imports(target, &facts)?,
                &resolvers[index],
                &workspace,
            )
        })
        .collect::<Result<Vec<_>>>()?;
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
