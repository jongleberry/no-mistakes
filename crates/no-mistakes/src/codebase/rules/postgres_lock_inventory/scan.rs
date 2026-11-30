use super::options::LockScanTarget;
use super::{CompiledOptions, LockInventoryReport};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::compile_sql_include;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_postgres_engine::lock_inventory::{
    build_report, record_embedded_calls, record_sql_statement, FileInventory, Occurrence,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn collect(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    facts: &dyn SqlFactContext,
) -> Result<LockInventoryReport> {
    let sql = compile_sql_include(&options.schema.sql_include)?;
    let rows = files
        .par_iter()
        .filter_map(|path| {
            let row = match options.classify_file(root, path, &sql)? {
                LockScanTarget::Sql => native(options, path, facts),
                LockScanTarget::TypeScript => typescript(options, path, facts),
            };
            Some(row.map(|row| (relative_slash_path(root, path), row)))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(build_report(
        &options.baseline_file,
        options.baseline_unanalyzed,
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
        record_embedded_calls(&mut row, &embedded.calls, statements, &options.helpers);
    }
    Ok(row)
}
