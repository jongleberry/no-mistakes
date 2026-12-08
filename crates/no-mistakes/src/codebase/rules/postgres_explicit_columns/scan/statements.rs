use no_mistakes_postgres_rules::explicit_columns::{
    executed_unresolved_star, sql_finding, star_findings, ExecutedStarContext,
};
use super::SqlStarProjectionFact;
use super::source::physical_source;
use super::{standalone, CompiledOptions};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::postgres::{SchemaCatalog, SqlStatementFileFacts};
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
        let is_native = file_index < native_statement_count;
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        if is_native {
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
        let env = StarScanEnv {
            root,
            opts,
            catalog,
            sources,
            prepared,
            is_native,
            file,
            rel: &rel,
            source: source.as_ref(),
        };
        for (select_index, select) in file.selects.iter().enumerate() {
            for (star_index, star) in select.star_projections.iter().enumerate() {
                env.scan_star(
                    SqlFactSite::Star(select_index, star_index),
                    star,
                    false,
                    findings,
                    &mut dedup,
                );
            }
        }
        if opts.policy.check_returning {
            for (star_index, star) in file.returning_stars.iter().enumerate() {
                env.scan_star(
                    SqlFactSite::ReturningStar(star_index),
                    star,
                    true,
                    findings,
                    &mut dedup,
                );
            }
        }
    }
}

struct StarScanEnv<'a> {
    root: &'a Path,
    opts: &'a CompiledOptions,
    catalog: &'a SchemaCatalog,
    sources: &'a SourceStore,
    prepared: &'a dyn SqlFactContext,
    is_native: bool,
    file: &'a SqlStatementFileFacts,
    rel: &'a str,
    source: Option<&'a std::sync::Arc<str>>,
}

impl<'a> StarScanEnv<'a> {
    fn scan_star(
        &self,
        site: SqlFactSite,
        star: &SqlStarProjectionFact,
        returning: bool,
        findings: &mut PostgresFindings,
        dedup: &mut VariantFindingDedup<'_>,
    ) {
        let (kind, verb) = if returning {
            ("RETURNING *", "returns")
        } else {
            ("SELECT *", "reads")
        };
        let (physical_rel, physical_source) =
            physical_source(self.root, self.sources, self.file, &site, self.rel, self.source);
        let produced = star_findings(
            &physical_rel,
            std::slice::from_ref(star),
            kind,
            verb,
            &self.opts.policy,
            self.catalog,
        );
        if produced.is_empty() {
            let ctx = standalone::WidthContext {
                facts: self.prepared,
                opts: self.opts,
                catalog: self.catalog,
                file: &physical_rel,
                source: physical_source.as_deref(),
                is_native: self.is_native,
            };
            if let Some(finding) = standalone::width_uncertainty(ctx, star, returning) {
                dedup.push(
                    findings,
                    self.file,
                    site.clone(),
                    physical_source.as_deref(),
                    finding,
                );
            } else if !self.is_native {
                if let Some(advisory) = executed_unresolved_star(
                    &self.opts.policy,
                    self.catalog,
                    ExecutedStarContext {
                        rel: &physical_rel,
                        source: physical_source.as_deref(),
                        returning,
                        from_variant: self.file.variant_locations.is_some(),
                    },
                    star,
                ) {
                    self.prepared.record_sql_advisory(advisory);
                }
            }
        }
        for finding in produced {
            dedup.push_and_record(
                findings,
                self.file,
                site.clone(),
                physical_source.as_deref(),
                finding,
                |recorded| {
                    if self.is_native {
                        self.prepared.prepared().record_baseline_native_finding(
                            recorded,
                            &self.file.path,
                            (star.line.max(1), star.column.max(1)),
                        );
                    }
                },
            );
        }
    }
}
