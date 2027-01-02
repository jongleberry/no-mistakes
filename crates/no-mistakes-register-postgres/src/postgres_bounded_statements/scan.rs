use super::view_bounds::ViewBounds;
use super::{CompiledOptions, RULE_ID};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};
mod emit;
mod groups;
mod judge;
mod replay;
mod verdicts;

use no_mistakes_postgres_rules::bounded_statements::messages::finding;
pub(super) use replay::needs_table_facts;

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    prepared: Option<&dyn SqlFactContext>,
    anchor: &no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let prepared =
        prepared.ok_or_else(|| anyhow::anyhow!("prepared PostgreSQL facts are required"))?;
    // A skipped query might still use an allowance. Keep the other sites
    // and their suppressions, but defer claims about unused entries.
    let readable =
        no_mistakes_core::codebase::rules::prepared_postgres_scan::readable_sites(files, sources);
    let inputs = no_mistakes_core::codebase::rules::collect_prepared_sql_inputs(
        root,
        readable.as_deref().unwrap_or(files),
        &opts.schema,
        &opts.schema_catalog_path,
        &opts.embedded,
        Some(prepared),
    )?;
    let catalog = inputs.catalog;
    let mut views = ViewBounds::compile(&opts.view_bounds, catalog)?;
    views.complete_sets =
        super::complete_sets::CompleteSets::compile(&opts.complete_set_writes, catalog)?;
    views.keys = super::column_bounds::ColumnBounds::compile(&opts.column_bounds, catalog)?;
    super::column_bound_advice::advise_unverified(root, sources, prepared, opts, anchor);
    views.domain_rows = opts.max_domain_rows;
    let native_statement_count = inputs.native_statement_count;
    let statements = inputs.statements;
    let embedded = inputs.embedded;
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    let mut attribution =
        no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    if prepared.wants_sql_verdicts() {
        verdicts::record(root, opts, &embedded, catalog, &views, prepared)?;
    }
    for file in embedded {
        let rel = relative_slash_path(root, &file.path);
        for (index, call) in file.calls.iter().enumerate() {
            if opts.fail_unanalyzable && call.is_unanalyzable() {
                let unrecoverable = no_mistakes_postgres_engine::rule_options::unrecoverable_sql(
                    "executed SQL is not statically recoverable for bounded statements",
                );
                findings.push(crate::query_gap::unread(
                    prepared,
                    file,
                    index,
                    finding(
                        &rel,
                        call.line.max(1) as usize,
                        call.identifier_failure.as_deref().unwrap_or(&unrecoverable),
                        "unanalyzable",
                    ),
                ));
            }
        }
    }
    let mut accepted = std::collections::BTreeSet::new();
    let mut groups = groups::Groups::default();
    let mut advice_groups = groups::Groups::default();
    let mut advice = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut start = 0;
    while start < statements.len() {
        let mut end = start + 1;
        while end < statements.len() && statements[end].path == statements[start].path {
            end += 1;
        }
        let rel = relative_slash_path(root, &statements[start].path);
        let source = no_mistakes_rule_kernel::source_access::read_language_source(
            sources,
            &statements[start].path,
        );
        for (offset, file) in statements[start..end].iter().copied().enumerate() {
            let file_index = start + offset;
            if opts.advise_unanalyzable && file_index < native_statement_count {
                crate::native_sql_advice::record_parse_failures(
                    prepared,
                    RULE_ID,
                    &opts.embedded,
                    &rel,
                    source.as_deref().unwrap_or_default(),
                    file,
                );
            }
            if opts.fail_unanalyzable && file.parse_failed {
                let before = findings.len();
                for (site, line) in file.parse_failure_sites() {
                    dedup.push(
                        &mut findings,
                        file,
                        site,
                        source.as_deref(),
                        finding(
                            &rel,
                            line,
                            "SQL could not be analyzed for bounded statements",
                            "unanalyzable",
                        ),
                    );
                }
                crate::query_gap::invalid_since(prepared, file, &rel, &mut findings, before);
            }
        }
        judge::file(
            judge::FileInput {
                prepared,
                opts,
                catalog,
                views: &views,
                findings: &mut findings,
                advice: &mut advice,
                groups: &mut groups,
                advice_groups: &mut advice_groups,
                attribution: &mut attribution,
                native_statement_count,
                accepted: &mut accepted,
            },
            start,
            &statements[start..end],
            &rel,
            source.as_deref(),
        );
        start = end;
    }
    groups.finish(&mut findings, root, sources, &opts.allow);
    advice_groups.finish(&mut advice, root, sources, &opts.allow);
    let mut redundant = super::redundant_allow::plan(&findings, &advice, &accepted, opts, anchor);
    if readable.is_some() {
        redundant.allow = redundant.allow.with_unused_audit(false);
        redundant.findings = Default::default();
    }
    Ok(super::bodies::finish(
        prepared, opts, root, sources, findings, advice, redundant,
    ))
}

pub(super) fn statement_directive_line(source: Option<&str>, line: usize) -> Option<usize> {
    use no_mistakes_core::codebase::ts_source::{written_disable_directive, DisableDirective};
    match written_disable_directive(source?, Some(line.try_into().ok()?), RULE_ID)? {
        DisableDirective::Line { .. } | DisableDirective::NextLine { .. } => Some(line),
        DisableDirective::File { .. } => None,
    }
}
