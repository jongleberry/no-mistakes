use super::options::LockScanTarget;
use super::{CompiledOptions, LockInventoryReport};
use crate::postgres::compile_sql_include;
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_postgres_engine::lock_inventory::{
    build_report, reasons, record_embedded_calls, record_sql_statement, FileInventory, Occurrence,
};
use no_mistakes_rule_kernel::source_access::reread_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) mod gaps;

pub(super) fn collect(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<LockInventoryReport> {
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
    let gaps = gaps::Gaps::collect(options, facts, &scanned_ts)?;
    let rows = files
        .par_iter()
        .filter_map(|path| {
            let row = match options.classify_file(root, path, &sql)? {
                LockScanTarget::Sql => native(options, path, sources, facts),
                LockScanTarget::TypeScript => {
                    typescript(options, path, sources, facts, &scanned_ts, &gaps)
                }
                LockScanTarget::Rust => super::rust::scan(options, path, sources, facts),
            };
            Some(row.map(|row| (relative_slash_path(root, path), row)))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(build_report(
        &options.baseline_file,
        options.baseline_unanalyzed,
        options.reason().map(|(_, window)| window),
        rows,
    ))
}

fn native(
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<FileInventory> {
    let mut row = FileInventory::default();
    let Some(statements) = facts.prepared().postgres_readable_statements(path, None)? else {
        row.scan_failure = Some("SQL source could not be read");
        return Ok(row);
    };
    let source = reread_source(sources, path);
    for statement in statements {
        record_sql_statement(
            &mut row,
            statement,
            &options.helpers,
            source.as_deref(),
            options.reason(),
        );
    }
    if let Some((marker, _)) = options.reason() {
        if !row.sites.is_empty() {
            let source =
                no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
                    .unwrap_or_default();
            row.reason_lines.extend(
                reasons::sql_markers(&source, marker)
                    .into_iter()
                    .map(|(line, _, reason)| (line, reason)),
            );
        }
    }
    Ok(row)
}

fn typescript(
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    scanned_ts: &FxHashSet<&Path>,
    gaps: &gaps::Gaps,
) -> Result<FileInventory> {
    let mut row = FileInventory::default();
    let Some(file) = facts
        .prepared()
        .ts
        .get(path)
        .filter(|file| file.parse_error.is_none())
    else {
        row.scan_failure = Some("TypeScript source could not be analyzed");
        return Ok(row);
    };
    if options.has_helpers() {
        for call in &file.ts.call_sites {
            let terminal = call.callee.rsplit('.').next().unwrap_or(&call.callee);
            if options.matches_helper(&call.callee, terminal) {
                row.sites.push(Occurrence {
                    line: call.line as usize,
                    inserted_row: 0,
                    column: call.offset as usize,
                    category: "helper".into(),
                    fingerprint: format!(
                        "ts:{}:{}:{}",
                        call.callee,
                        call.arg_count,
                        call.args.join(",")
                    ),
                    legacy_fingerprint: None,
                    routine_reason: None,
                });
            }
        }
    }
    if options.scans_executors() {
        let embedded = facts.embedded_sql(path, &options.embedded)?;
        let statements = facts.postgres_statements(path, Some(&options.embedded))?;
        let source = reread_source(sources, path);
        let reason = options.reason();
        record_embedded_calls(
            &mut row,
            &embedded.calls,
            statements,
            &options.helpers,
            reason,
            source.as_deref(),
            Some(&embedded.inventory_helpers.covered_spans),
        );
        let mut helper_calls: Vec<_> = embedded
            .inventory_helper_calls
            .iter()
            .filter(|entry| {
                entry
                    .origin_file
                    .as_deref()
                    .is_none_or(|origin| !scanned_ts.contains(origin))
            })
            .map(|entry| entry.call.clone())
            .collect();
        gaps.append(
            path,
            embedded,
            source.as_deref().unwrap_or_default(),
            &mut helper_calls,
        );
        for call in &helper_calls {
            let helper_calls = std::slice::from_ref(call);
            let first_helper = row.sites.len();
            let helper_statements = gaps::helper_call_statements(helper_calls);
            record_embedded_calls(
                &mut row,
                helper_calls,
                &helper_statements,
                &options.helpers,
                reason,
                source.as_deref(),
                None,
            );
            // An earlier caller must not consume an existing SQL site's ordinal.
            for site in &mut row.sites[first_helper..] {
                site.line = call.line as usize;
                site.fingerprint.insert_str(0, "executor-helper:");
            }
        }
    }
    if let Some((marker, _)) = options.reason() {
        if !row.sites.is_empty() {
            let source =
                no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
                    .unwrap_or_default();
            let spans = file
                .postgres()
                .embedded_sql
                .first()
                .map_or(&[][..], |(_, facts)| facts.source_comment_spans.as_slice());
            row.reason_lines
                .extend(reasons::ts_lines(&source, spans, marker));
        }
    }
    Ok(row)
}
