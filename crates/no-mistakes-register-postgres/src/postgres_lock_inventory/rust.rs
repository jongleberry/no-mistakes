use super::CompiledOptions;
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_postgres_engine::lock_inventory::{
    reasons, record_embedded_calls, FileInventory, Occurrence,
};
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::Path;

pub(super) fn scan(
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<FileInventory> {
    let mut row = FileInventory::default();
    let source = reread_source(sources, path);
    let prepared = facts.prepared();
    // A file whose facts are missing or whose parse failed is reported, not skipped.
    let embedded = facts.embedded_sql(path, &options.embedded);
    let parse_failed = prepared
        .postgres()
        .embedded_parse_failures
        .iter()
        .any(|failure| failure.path == path);
    let (Some(source), Ok(embedded), false) = (source, embedded, parse_failed) else {
        row.scan_failure = Some("Rust source could not be analyzed");
        return Ok(row);
    };
    let statements = facts.postgres_statements(path, Some(&options.embedded))?;
    if options.has_helpers() {
        for site in embedded.rust.iter().flat_map(|rust| &rust.call_sites) {
            let terminal = site.callee.rsplit('.').next().unwrap_or(&site.callee);
            if options.matches_helper(&site.callee, terminal) {
                row.sites.push(Occurrence {
                    line: site.line as usize,
                    inserted_row: 0,
                    column: site.offset as usize,
                    category: "helper".into(),
                    fingerprint: format!("rs:{}:{}", site.callee, site.arg_count),
                    legacy_fingerprint: None,
                    routine_reason: None,
                });
            }
        }
    }
    record_embedded_calls(
        &mut row,
        &embedded.calls,
        statements,
        &options.helpers,
        options.reason(),
        Some(&source),
        None,
    );
    if let Some((marker, _)) = options.reason() {
        if !row.sites.is_empty() {
            row.reason_lines.extend(reasons::ts_lines(
                &source,
                &embedded.source_comment_spans,
                marker,
            ));
        }
    }
    Ok(row)
}
