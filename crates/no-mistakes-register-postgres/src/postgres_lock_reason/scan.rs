use super::followed::Followed;
use super::options::CompiledOptions;
use crate::postgres::{compile_sql_include, EmbeddedSqlCall, EmbeddedSqlKind};
use crate::postgres_lock_inventory::options::LockScanTarget;
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_postgres_rules::lock_reason::{
    check_native,
    findings::{unanalyzable_finding, FileOutcome},
    HandOffs, TypeScriptFile,
};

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
    let scanned_ts: FxHashSet<&Path> = files
        .iter()
        .filter(|path| {
            matches!(
                options.classify_file(root, path, &sql),
                Some(LockScanTarget::TypeScript)
            )
        })
        .map(PathBuf::as_path)
        .collect();
    let followed = Followed::collect(options, sources, facts, &scanned_ts)?;
    let rows = files
        .par_iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            match options.classify_file(root, path, &sql)? {
                LockScanTarget::Sql => Some(native(options, path, &rel, sources, facts)),
                LockScanTarget::TypeScript => {
                    Some(typescript(options, path, &rel, sources, facts, &followed))
                }
                LockScanTarget::Rust => {
                    Some(super::rust::scan(options, path, &rel, sources, facts))
                }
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
    check_native(&options.policy(), path, rel, sources, statements)
}

fn typescript(
    options: &CompiledOptions,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    followed: &Followed<'_>,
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
    let fragments = &followed.fragments;
    let followed = followed.in_file(path).map(|calls| HandOffs {
        silent: &calls.silent,
        unlisted: calls
            .unlisted
            .iter()
            .map(|(&span, (line, name))| EmbeddedSqlCall {
                execution_range: span,
                line: *line,
                callee: name.clone(),
                lock_helper_origin: true,
                kind: EmbeddedSqlKind::Dynamic,
                ..Default::default()
            })
            .collect(),
    });
    let input = TypeScriptFile {
        fragments,
        path,
        sources,
        syntax: postgres.lock_reason_syntax.as_ref(),
        spans: postgres
            .embedded_sql
            .first()
            .map_or(&[], |(_, facts)| &facts.source_comment_spans),
        embedded: if options.scans_executors() {
            Some((
                facts.embedded_sql(path, &options.embedded)?,
                facts.postgres_statements(path, Some(&options.embedded))?,
            ))
        } else {
            None
        },
        followed,
    };
    let calls = file
        .ts
        .call_sites
        .iter()
        .map(|call| (call.callee.as_str(), call.line as usize, call.offset));
    Ok(input.check(&options.policy(), rel, calls, |span, call| {
        facts.prepared().record_baseline_sql_gap(
            path,
            span,
            call.line,
            (&options.embedded, false),
            call.sql_text
                .iter()
                .chain(call.variants.iter().map(|variant| &variant.sql_text))
                .map(String::as_str),
        );
    }))
}
