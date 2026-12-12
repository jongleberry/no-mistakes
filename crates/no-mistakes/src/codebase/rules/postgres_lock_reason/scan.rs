use super::comments_index::{CommentIndex, TsComments};
use super::findings::{
    is_lock_category, matches_sql_helper, statement_has_lock_work, unanalyzable_finding,
    FileOutcome, SiteIdentity, ADVISORY_GAP, PARSE_GAP, ROUTINE_GAP,
};
use super::options::CompiledOptions;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{compile_sql_include, SqlStatementFileFacts};
use crate::codebase::rules::postgres_lock_inventory::options::LockScanTarget;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::Result;
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn collect(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<FileOutcome> {
    let sql = compile_sql_include(&options.schema.sql_include)?;
    let rows = files
        .par_iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            match options.classify_file(root, path, &sql)? {
                LockScanTarget::Sql => Some(native(options, path, &rel, sources, facts)),
                LockScanTarget::TypeScript => Some(typescript(options, path, &rel, sources, facts)),
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let mut out = FileOutcome::default();
    for row in rows {
        out.append(row);
    }
    Ok(out)
}

fn native(
    options: &CompiledOptions,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<FileOutcome> {
    let mut out = FileOutcome::default();
    let Some(statements) = facts.prepared().postgres_readable_statements(path, None)? else {
        out.unanalyzable
            .push(unanalyzable_finding(rel, 1, "SQL source could not be read"));
        return Ok(out);
    };
    for statement in statements {
        record_sql_gaps(options, rel, statement, &mut out);
    }
    if !statements
        .iter()
        .any(|s| !s.parse_failed && statement_has_lock_work(options, s))
    {
        return Ok(out);
    }
    let source = sources.read_source_path(path)?;
    let comments = CommentIndex::for_sql(&source).with_marker(&options.marker);
    for statement in statements
        .iter()
        .filter(|s| !s.parse_failed && statement_has_lock_work(options, s))
    {
        for lock in statement
            .lock_inventory
            .iter()
            .filter(|lock| is_lock_category(&lock.category))
        {
            let status = comments.status_for_sql_statement(
                lock.statement_start_line,
                lock.statement_start_column,
                lock.statement_end_line,
            );
            let isolation = lock.isolation_at(&statement.lock_isolation, None);
            out.push_reason(
                rel,
                (lock.line, SiteIdentity::local(lock.line, lock.column)),
                &lock.category,
                status,
                &options.marker,
                isolation,
            );
        }
        for call in statement
            .function_calls
            .iter()
            .filter(|call| matches_sql_helper(options, call))
        {
            let status = comments.status_for_sql_line(call.line, call.column);
            let isolation =
                call.isolation_at(&statement.lock_isolation, call.line, call.column, None);
            out.push_reason(
                rel,
                (call.line, SiteIdentity::local(call.line, call.column)),
                "helper",
                status,
                &options.marker,
                isolation,
            );
        }
    }
    Ok(out)
}

fn typescript(
    options: &CompiledOptions,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<FileOutcome> {
    let mut out = FileOutcome::default();
    let Some(file) = facts
        .prepared()
        .ts
        .get(path)
        .filter(|file| file.parse_error.is_none())
    else {
        out.unanalyzable.push(unanalyzable_finding(
            rel,
            1,
            "TypeScript source could not be analyzed",
        ));
        return Ok(out);
    };
    let postgres = file.postgres();
    let mut ts_comments = TsComments {
        path,
        sources,
        syntax: postgres.lock_reason_syntax.as_ref(),
        marker: &options.marker,
        spans: postgres
            .embedded_sql
            .first()
            .map_or(&[], |(_, facts)| &facts.source_comment_spans),
        locks: Default::default(),
        index: None,
    };
    let mut helpers = Vec::new();
    if options.has_helpers() {
        for call in &file.ts.call_sites {
            let terminal = call.callee.rsplit('.').next().unwrap_or(&call.callee);
            if !options.matches_helper(&call.callee, terminal) {
                continue;
            }
            ts_comments.locks.calls.push(call.offset);
            helpers.push(call);
        }
    }
    if options.scans_executors() {
        super::embedded::collect(options, path, rel, facts, &mut ts_comments, &mut out)?;
    }
    for call in helpers {
        let status = ts_comments
            .get()
            .map_or(super::comment::ReasonStatus::Absent, |comments| {
                comments.status_for_ts_offset(call.line as usize, call.offset)
            });
        out.push_reason(
            rel,
            (
                call.line as usize,
                SiteIdentity::local(0, call.offset as usize),
            ),
            "helper",
            status,
            &options.marker,
            SqlIsolation::Unknown,
        );
    }
    Ok(out)
}

fn record_sql_gaps(
    options: &CompiledOptions,
    rel: &str,
    statement: &SqlStatementFileFacts,
    out: &mut FileOutcome,
) {
    for (_, line) in statement.parse_failure_sites() {
        out.unanalyzable
            .push(unanalyzable_finding(rel, line, PARSE_GAP));
    }
    for &(line, _) in &statement.lock_inventory_unanalyzed {
        out.rule_local_gaps
            .push(unanalyzable_finding(rel, line, ROUTINE_GAP));
    }
    for (line, _) in super::gaps::unmatched_advisories(options, statement) {
        out.rule_local_gaps
            .push(unanalyzable_finding(rel, line, ADVISORY_GAP));
    }
}
