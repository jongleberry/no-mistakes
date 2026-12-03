use super::{finding, CompiledOptions};
use crate::codebase::postgres::EmbeddedSqlFileFacts;
use crate::codebase::rules::PostgresFindings;

pub(super) fn record(
    rel: &str,
    findings: &mut PostgresFindings,
    file: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
) {
    super::diagnostic::report_unrecoverable_calls(rel, file, opts, findings);
    for (index, fragment) in file.fragments.iter().enumerate() {
        if fragment.sql_text.is_none()
            && file.fragment_variants.get(index).is_none_or(Vec::is_empty)
            && opts.fail_standalone_unanalyzable
        {
            findings.push(finding(
                rel,
                fragment.line.max(1) as usize,
                "builder SQL is not statically recoverable for shape policy",
                opts.shapes.unanalyzable_target(),
            ));
        }
    }
}
