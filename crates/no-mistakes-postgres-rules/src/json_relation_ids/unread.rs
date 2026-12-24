//! Say which queries the JSON key check could not read.
use super::RULE_ID;
use crate::lock_reason::is_unresolved_call;
use crate::unread::start_may;
use no_mistakes_postgres_engine::embedded::column_write_may_start;
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;

/// One finding for each query that was not read and may write a column.
pub fn unread_findings<'a>(
    file: &'a str,
    embedded: &'a EmbeddedSqlFileFacts,
) -> impl Iterator<Item = RuleFinding> + 'a {
    embedded
        .calls
        .iter()
        .zip(&embedded.call_spans)
        .filter(|(call, &span)| {
            (is_unresolved_call(call) || call.is_unanalyzable())
                && start_may(call, None, embedded, span, column_write_may_start)
        })
        .map(move |(call, _)| {
            let line = call.line.max(1) as usize;
            RuleFinding {
                rule: RULE_ID.to_string(),
                file: file.to_string(),
                line,
                message: format!(
                    "{file}:{line}: cannot verify {RULE_ID} (executor SQL could not be resolved). Rewrite the query so its SQL can be statically analyzed, suppress with `// no-mistakes-disable-next-line {RULE_ID}: reason`, or set options.unanalyzable to ignore."
                ),
                import: None,
                target: Some("unanalyzable".to_string()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            }
        })
}
