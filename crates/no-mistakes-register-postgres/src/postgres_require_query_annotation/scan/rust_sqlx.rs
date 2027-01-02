use super::findings_for_call;
use anyhow::Context;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::ts_source::relative_slash_path;

pub(crate) fn extend(
    findings: &mut no_mistakes_core::codebase::rules::PostgresFindings,
    root: &std::path::Path,
    opts: &super::super::CompiledOptions,
    files: &[std::path::PathBuf],
    prepared: &CheckFactMap,
) -> anyhow::Result<()> {
    for path in files {
        if !no_mistakes_postgres_engine::prepared::rust_sql::supports(path, &opts.embedded) {
            continue;
        }
        let file = prepared
            .embedded_sql(path, &opts.embedded)
            .with_context(|| {
                format!(
                    "{} failed to collect embedded SQL facts",
                    super::super::RULE_ID
                )
            })?;
        let rel = relative_slash_path(root, &file.path);
        for (index, call) in file.calls.iter().enumerate() {
            if !call.execution_awaited {
                continue;
            }
            if call.sql_text.is_some() {
                findings.extend(findings_for_call(&rel, call));
            } else if opts.unanalyzable_sql == super::super::UnanalyzableSql::Report {
                findings.push(crate::query_gap::unread(
                    prepared,
                    file,
                    index,
                    super::unread_annotation(&rel, call.line),
                ));
            }
        }
    }
    Ok(())
}
