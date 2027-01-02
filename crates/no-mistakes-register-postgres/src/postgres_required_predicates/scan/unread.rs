use super::{evaluator, relative_slash_path, Path, SqlFactContext};

pub(super) fn append_unrecoverable_embedded(
    root: &Path,
    embedded: &[&crate::postgres::EmbeddedSqlFileFacts],
    context: &dyn SqlFactContext,
    findings: &mut no_mistakes_core::codebase::rules::PostgresFindings,
) {
    for file in embedded {
        let rel = relative_slash_path(root, &file.path);
        for (index, call) in file
            .calls
            .iter()
            .enumerate()
            .filter(|(_, call)| call.is_unanalyzable())
        {
            findings.push(crate::query_gap::unread(
                context,
                file,
                index,
                evaluator::sql_finding(
                    &rel,
                    call.line.max(1) as usize,
                    &context.unrecoverable_sql_message(
                        "executed SQL is not statically recoverable for required predicates",
                    ),
                    Some("unanalyzable"),
                    None,
                ),
            ));
        }
    }
}
