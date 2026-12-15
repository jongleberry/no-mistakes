use super::finding;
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
