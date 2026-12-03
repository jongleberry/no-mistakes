use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::statements::{SqlFactSite, SqlStarProjectionFact};
use crate::codebase::postgres::SchemaCatalog;
use crate::codebase::rules::PostgresFindings;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use std::path::{Path, PathBuf};

mod fragments;
mod source;
mod standalone;
mod verdicts;
use no_mistakes_postgres_rules::explicit_columns::{
    executed_unresolved_star, sql_finding, star_findings, ExecutedStarContext,
};
use source::physical_source;
pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    prepared: Option<&dyn SqlFactContext>,
) -> anyhow::Result<PostgresFindings> {
    // Every entrypoint prepares request-owned SQL facts before reaching this scan.
    let prepared =
        prepared.ok_or_else(|| anyhow::anyhow!("prepared PostgreSQL facts are required"))?;
    let inputs = crate::codebase::rules::collect_prepared_sql_inputs(
        root,
        files,
        &opts.schema,
        &opts.schema_catalog_path,
        &opts.policy.embedded,
        Some(prepared),
    )?;
    let catalog = inputs.catalog;
    let native_statement_count = inputs.native_statement_count;
    let statements = inputs.statements;
    let embedded = inputs.embedded;
    let mut findings = PostgresFindings::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    if prepared.wants_sql_verdicts() {
        verdicts::record(root, opts, &embedded, catalog, prepared)?;
    }
    standalone::scan_calls(root, opts, &embedded, prepared, &mut findings);
    for (file_index, file) in statements.into_iter().enumerate() {
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        if file_index < native_statement_count {
            standalone::parse_advice(prepared, opts, &rel, source.as_deref(), file);
        }
        if opts.fail_unanalyzable && file.parse_failed {
            for (site, line) in file.parse_failure_sites() {
                dedup.push(
                    &mut findings,
                    file,
                    site,
                    source.as_deref(),
                    sql_finding(
                        &rel,
                        line,
                        "SQL could not be analyzed for explicit columns",
                        "unanalyzable",
                    ),
                );
            }
        }
        let from_variant = file.variant_locations.is_some();
        for (select_index, select) in file.selects.iter().enumerate() {
            for (star_index, star) in select.star_projections.iter().enumerate() {
                let site = SqlFactSite::Star(select_index, star_index);
                let (physical_rel, physical_source) =
                    physical_source(root, sources, file, &site, &rel, source.as_ref());
                let produced = star_findings(
                    &physical_rel,
                    std::slice::from_ref(star),
                    "SELECT *",
                    "reads",
                    &opts.policy,
                    catalog,
                );
                if produced.is_empty() && file_index < native_statement_count {
                    if let Some(finding) = standalone::width_uncertainty(
                        prepared,
                        opts,
                        catalog,
                        &physical_rel,
                        physical_source.as_deref(),
                        star,
                        false,
                    ) {
                        dedup.push(
                            &mut findings,
                            file,
                            site.clone(),
                            physical_source.as_deref(),
                            finding,
                        );
                    }
                }
                if produced.is_empty() && file_index >= native_statement_count {
                    if let Some(advisory) = executed_unresolved_star(
                        &opts.policy,
                        catalog,
                        ExecutedStarContext {
                            rel: &physical_rel,
                            source: physical_source.as_deref(),
                            returning: false,
                            from_variant,
                        },
                        star,
                    ) {
                        prepared.record_sql_advisory(advisory);
                    }
                }
                for finding in produced {
                    dedup.push_and_record(
                        &mut findings,
                        file,
                        site.clone(),
                        physical_source.as_deref(),
                        finding,
                        |recorded| {
                            if file_index < native_statement_count {
                                prepared.prepared().record_baseline_native_finding(
                                    recorded,
                                    &file.path,
                                    (star.line.max(1), star.column.max(1)),
                                );
                            }
                        },
                    );
                }
            }
        }
        if opts.policy.check_returning {
            for (star_index, star) in file.returning_stars.iter().enumerate() {
                let site = SqlFactSite::ReturningStar(star_index);
                let (physical_rel, physical_source) =
                    physical_source(root, sources, file, &site, &rel, source.as_ref());
                let produced = star_findings(
                    &physical_rel,
                    std::slice::from_ref(star),
                    "RETURNING *",
                    "returns",
                    &opts.policy,
                    catalog,
                );
                if produced.is_empty() && file_index < native_statement_count {
                    if let Some(finding) = standalone::width_uncertainty(
                        prepared,
                        opts,
                        catalog,
                        &physical_rel,
                        physical_source.as_deref(),
                        star,
                        true,
                    ) {
                        dedup.push(
                            &mut findings,
                            file,
                            site.clone(),
                            physical_source.as_deref(),
                            finding,
                        );
                    }
                }
                if produced.is_empty() && file_index >= native_statement_count {
                    if let Some(advisory) = executed_unresolved_star(
                        &opts.policy,
                        catalog,
                        ExecutedStarContext {
                            rel: &physical_rel,
                            source: physical_source.as_deref(),
                            returning: true,
                            from_variant,
                        },
                        star,
                    ) {
                        prepared.record_sql_advisory(advisory);
                    }
                }
                for finding in produced {
                    dedup.push_and_record(
                        &mut findings,
                        file,
                        site.clone(),
                        physical_source.as_deref(),
                        finding,
                        |recorded| {
                            if file_index < native_statement_count {
                                prepared.prepared().record_baseline_native_finding(
                                    recorded,
                                    &file.path,
                                    (star.line.max(1), star.column.max(1)),
                                );
                            }
                        },
                    );
                }
            }
        }
    }
    fragments::scan(
        root,
        opts,
        &embedded,
        catalog,
        sources,
        prepared,
        &mut findings,
    );
    findings.sort();
    Ok(findings)
}
