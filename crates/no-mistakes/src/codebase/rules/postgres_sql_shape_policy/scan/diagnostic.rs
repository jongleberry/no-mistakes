use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(in crate::codebase::rules::postgres_sql_shape_policy) fn finding(
    file: &str,
    line: usize,
    message: &str,
    target: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.to_string()),
    }
}

pub(super) fn report_unrecoverable_calls(
    rel: &str,
    file: &crate::codebase::postgres::EmbeddedSqlFileFacts,
    opts: &super::CompiledOptions,
    findings: &mut crate::codebase::rules::PostgresFindings,
) {
    for call in &file.calls {
        if opts.fail_unanalyzable && call.is_unanalyzable() {
            findings.push(finding(
                rel,
                call.line.max(1) as usize,
                "executed SQL is not statically recoverable for shape policy",
                opts.shapes.unanalyzable_target(),
            ));
        }
    }
}
