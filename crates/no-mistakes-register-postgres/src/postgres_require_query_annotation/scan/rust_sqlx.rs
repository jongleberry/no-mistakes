use super::findings_for_call;
use anyhow::Context;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;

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
        for call in &file.calls {
            if !call.execution_awaited {
                continue;
            }
            if call.sql_text.is_some() {
                findings.extend(findings_for_call(&rel, call));
            } else if opts.unanalyzable_sql == super::super::UnanalyzableSql::Report {
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: super::super::RULE_ID.to_string(),
                    file: rel.clone(),
                    line: call.line as usize,
                    message: format!("{rel}:{}: query annotation cannot be verified because the leading SQL is unanalyzable; make the prefix static or add a leading /* name */ annotation", call.line),
                    import: None,
                    target: Some("annotation".to_string()),
                });
            }
        }
    }
    Ok(())
}
