use no_mistakes_postgres_rules::explicit_columns::{executed_unresolved_star, sql_finding, star_findings, ExecutedStarContext};
use super::source::physical_source;
use super::{standalone, CompiledOptions};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::rules::prepared_postgres_scan::PreparedSqlInputs;
use crate::codebase::rules::{PostgresFindings, VariantFindingDedup};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use std::path::Path;

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    sources: &SourceStore,
    prepared: &dyn SqlFactContext,
    inputs: &PreparedSqlInputs<'_>,
    findings: &mut PostgresFindings,
) {
    let catalog = inputs.catalog;
    let native_statement_count = inputs.native_statement_count;
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    for (file_index, file) in inputs.statements.iter().copied().enumerate() {
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        if file_index < native_statement_count {
            standalone::parse_advice(prepared, opts, &rel, source.as_deref(), file);
        }
        if opts.fail_unanalyzable && file.parse_failed {
            for (site, line) in file.parse_failure_sites() {
                dedup.push(
                    findings,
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
                            findings,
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
                        findings,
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
                            findings,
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
                        findings,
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
}
