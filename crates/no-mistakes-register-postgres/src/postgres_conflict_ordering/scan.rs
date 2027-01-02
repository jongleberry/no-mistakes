use crate::postgres::{recovered_sql_needs_insert_check, statements::SqlFactSite, EmbeddedSqlKind};
use crate::postgres_lock_ordering::{directive::has_safe_variant_directive, ordering_input};
use crate::query_gap;
use crate::CheckFactMapPostgresExt as _;
use anyhow::{Context, Result};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::rules::{
    index_sql_variants, PostgresFindings, VariantFindingDedup,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_postgres_rules::conflict_ordering::{
    analysis, exact, gate, requires_check, should_report_residual,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
mod sql_sources;
mod verdicts;
use super::{CompiledOptions, RULE_ID};

const OPAQUE_SQL_MESSAGE: &str =
    "keep executor SQL statically recoverable so canonical ON CONFLICT ordering can be checked";
const DYNAMIC_INSERT_MESSAGE: &str =
    "keep dynamic INSERT SQL statically parseable so canonical ON CONFLICT ordering can be checked";

pub(super) fn scan_with_sources(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<PostgresFindings> {
    let prepared = facts.prepared();
    let catalog = prepared.postgres_ordering_catalog(&opts.schema_catalog_path)?;
    let mut findings = PostgresFindings::default();
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    for path in files.iter().filter(|path| {
        no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
            || (opts.allow_rust
                && crate::postgres::prepared::rust_sql::supports(path, &opts.embedded))
    }) {
        let file = prepared
            .embedded_sql(path, &opts.embedded)
            .with_context(|| {
                format!(
                    "{RULE_ID} failed to collect embedded SQL facts from prepared analysis for {}",
                    path.display()
                )
            })?;
        let rel = relative_slash_path(root, &file.path);
        let (source, waivers) =
            match ordering_input(root, sources, prepared, file, RULE_ID, &opts.safe_directive) {
                Ok(input) => input,
                Err(gap) => {
                    findings.push(*gap);
                    continue;
                }
            };
        let statements =
            index_sql_variants(prepared.postgres_statements(path, Some(&opts.embedded))?);
        if facts.wants_sql_verdicts() {
            verdicts::record(&rel, &waivers, file, opts, catalog, &statements, facts);
        }
        let mut residual_reported = None;
        for (call_index, variant_index, original, call) in
            file.calls
                .iter()
                .enumerate()
                .flat_map(|(call_index, original)| {
                    original
                        .statement_calls()
                        .enumerate()
                        .map(move |(variant_index, call)| {
                            (call_index, variant_index, original, call)
                        })
                })
        {
            if has_safe_variant_directive(
                waivers[call_index].version(variant_index),
                call.sql_text.as_deref().unwrap_or_default(),
                &opts.safe_directive,
            ) {
                continue;
            }
            // Retained alternatives are complete statements even when more
            // outcomes remain. Check them, and report the residual separately.
            if should_report_residual(
                opts.fail_unanalyzable,
                residual_reported == Some(call_index),
                original,
                &call,
            ) {
                residual_reported = Some(call_index);
                let row = unanalyzable_sql(&rel, call.line, DYNAMIC_INSERT_MESSAGE);
                findings.push(query_gap::unread(facts, file, call_index, row));
            }
            let Some(sql) = checkable_sql(&call, opts, &rel, |finding| {
                findings.push(query_gap::unread(facts, file, call_index, finding));
            }) else {
                continue;
            };
            // Conflict-only preparation omits exact statements without a possible
            // INSERT conflict, including ordinary INSERTs. Dynamic SQL stays above.
            if !crate::postgres::may_have_insert_conflict(sql) {
                continue;
            }
            let statement = statements.get(&(call_index, variant_index)).copied();
            if !requires_check(sql, statement) {
                continue;
            }
            let statement = statement.ok_or_else(|| {
                let missing = if original.variants.is_empty() {
                    "prepared SQL facts are missing"
                } else {
                    "prepared SQL variant facts are missing"
                };
                anyhow::anyhow!("{RULE_ID}: {missing} for {rel}:{}", call.line)
            })?;
            if original.variants.is_empty() {
                let on_gap = |r: &mut RuleFinding| query_gap::invalid(facts, statement, r, &rel);
                findings.extend(exact::findings_with_gap(
                    &rel,
                    call.line as usize,
                    sql,
                    statement,
                    catalog,
                    opts.fail_unanalyzable,
                    on_gap,
                )?);
                continue;
            }
            let locations = exact::locations(statement, &rel, call.line as usize)?;
            let prepared = gate::prepared_conflicts(locations, statement.parse_failed);
            if prepared.unanalyzable
                && opts.fail_unanalyzable
                && analysis::contains_insert_conflict(sql)
            {
                let before = findings.len();
                let row = unanalyzable_sql(&rel, call.line, exact::UNPARSEABLE_MESSAGE);
                dedup.push(
                    &mut findings,
                    statement,
                    SqlFactSite::Origin,
                    Some(&source),
                    row,
                );
                query_gap::invalid_since(facts, statement, &rel, &mut findings, before);
            }
            for (index, finding) in analysis::findings_for_inserts(
                &rel,
                call.line as usize,
                prepared.conflicts,
                catalog,
                opts.fail_unanalyzable,
            ) {
                dedup.push(
                    &mut findings,
                    statement,
                    SqlFactSite::Conflict(index),
                    Some(&source),
                    finding,
                );
            }
        }
    }
    sql_sources::scan(root, opts, files, sources, catalog, &mut findings, facts)?;
    findings.sort();
    Ok(findings)
}

fn checkable_sql<'a>(
    call: &'a crate::postgres::EmbeddedSqlCall,
    opts: &CompiledOptions,
    rel: &str,
    mut emit: impl FnMut(RuleFinding),
) -> Option<&'a str> {
    let sql = call.sql_text.as_deref();
    if call.kind == EmbeddedSqlKind::Dynamic && call.variants.is_empty() {
        if opts.fail_unanalyzable && recovered_sql_needs_insert_check(sql) {
            let message = if sql.is_none() {
                OPAQUE_SQL_MESSAGE
            } else {
                DYNAMIC_INSERT_MESSAGE
            };
            emit(unanalyzable_sql(rel, call.line, message));
        }
        return None;
    }
    if sql.is_none() && opts.fail_unanalyzable {
        emit(unanalyzable_sql(rel, call.line, OPAQUE_SQL_MESSAGE));
    }
    sql
}

fn unanalyzable_sql(rel: &str, line: u32, message: &'static str) -> RuleFinding {
    analysis::finding(rel, line as usize, "unanalyzable-sql", message)
}

#[cfg(test)]
mod tests;
