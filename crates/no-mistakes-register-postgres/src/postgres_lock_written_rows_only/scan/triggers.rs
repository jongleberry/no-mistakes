use crate::CheckFactMapPostgresExt as _;
use no_mistakes_postgres_rules::lock_written_rows_only::scan::Output as _;
pub(super) fn trigger_file(
    root: &std::path::Path,
    options: &super::super::CompiledOptions,
    path: &std::path::Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &dyn no_mistakes_core::codebase::check_facts::SqlFactContext,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let mut out = super::Output::new(options, facts);
    let file = no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
    let Some(schema) = facts.prepared().postgres_readable_schema(path)? else {
        options.incomplete_files.insert(file);
        return Ok(out.into_findings());
    };
    options.checked_files.insert(file.clone());
    if schema
        .unanalyzable_statements
        .iter()
        .any(|statement| !statement.valid_unsupported)
    {
        options.incomplete_files.insert(file.clone());
    }
    let source = sources.read_source_path(path)?;
    for &line in &schema.trigger_row_lock_lines {
        let call = crate::postgres::EmbeddedSqlCall {
            line: line as u32,
            ..Default::default()
        };
        let site = super::Site {
            file: &file,
            source: &source,
            call: &call,
        };
        out.emit(&site, super::super::TRIGGER_LOCK, None, None, "a PL/pgSQL trigger function takes a row lock hidden from its callers; move coordination to a visible write path");
    }
    Ok(out.into_findings())
}
