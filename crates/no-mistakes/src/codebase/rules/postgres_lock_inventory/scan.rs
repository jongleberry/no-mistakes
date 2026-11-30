use super::options::LockScanTarget;
use super::{CompiledOptions, LockInventoryReport};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::compile_sql_include;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::Result;
use no_mistakes_postgres_engine::lock_inventory::{
    build_report, reasons, record_embedded_calls, record_sql_statement, FileInventory, Occurrence,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn collect(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    facts: &dyn SqlFactContext,
    sources: &SourceStore,
) -> Result<LockInventoryReport> {
    let sql = compile_sql_include(&options.schema.sql_include)?;
    let rows = files
        .par_iter()
        .filter_map(|path| {
            let target = options.classify_file(root, path, &sql)?;
            let row = match target {
                LockScanTarget::Sql => native(options, path, facts),
                LockScanTarget::TypeScript => typescript(options, path, facts),
            };
            Some(row.and_then(|mut row| {
                if let Some((marker, _)) = &options.reason_marker {
                    if !row.sites.is_empty() {
                        let source = sources.read_source_path(path)?;
                        match target {
                            LockScanTarget::Sql => row.reason_lines.extend(
                                reasons::sql_markers(&source, marker)
                                    .into_iter()
                                    .map(|(line, _)| line),
                            ),
                            LockScanTarget::TypeScript => {
                                let embedded = facts.embedded_sql(path, &options.embedded)?;
                                row.reason_lines.extend(reasons::ts_lines(
                                    &source,
                                    &embedded.source_comment_spans,
                                    marker,
                                ));
                            }
                        }
                    }
                }
                Ok((relative_slash_path(root, path), row))
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(build_report(
        &options.baseline_file,
        options.baseline_unanalyzed,
        options.reason_marker.as_ref().map(|(_, window)| *window),
        rows,
    ))
}

fn native(
    options: &CompiledOptions,
    path: &Path,
    facts: &dyn SqlFactContext,
) -> Result<FileInventory> {
    let mut row = FileInventory::default();
    let Some(statements) = facts.prepared().postgres_readable_statements(path, None)? else {
        row.gaps.push((1, "SQL source could not be read"));
        return Ok(row);
    };
    for statement in statements {
        record_sql_statement(&mut row, statement, &options.helpers);
    }
    Ok(row)
}

fn typescript(
    options: &CompiledOptions,
    path: &Path,
    facts: &dyn SqlFactContext,
) -> Result<FileInventory> {
    let mut row = FileInventory::default();
    let Some(file) = facts
        .prepared()
        .ts
        .get(path)
        .filter(|file| file.parse_error.is_none())
    else {
        row.gaps
            .push((1, "TypeScript source could not be analyzed"));
        return Ok(row);
    };
    if options.has_helpers() {
        for call in &file.ts.call_sites {
            let terminal = call.callee.rsplit('.').next().unwrap_or(&call.callee);
            if options.matches_helper(&call.callee, terminal) {
                row.sites.push(Occurrence {
                    line: call.line as usize,
                    column: call.offset as usize,
                    category: "helper".into(),
                    fingerprint: format!(
                        "ts:{}:{}:{}",
                        call.callee,
                        call.arg_count,
                        call.args.join(",")
                    ),
                });
            }
        }
    }
    if options.scans_executors() {
        let embedded = facts.embedded_sql(path, &options.embedded)?;
        let statements = facts.postgres_statements(path, Some(&options.embedded))?;
        record_embedded_calls(
            &mut row,
            &embedded.calls,
            statements,
            &options.helpers,
            options
                .reason_marker
                .as_ref()
                .map(|(marker, _)| marker.as_str()),
        );
    }
    Ok(row)
}
