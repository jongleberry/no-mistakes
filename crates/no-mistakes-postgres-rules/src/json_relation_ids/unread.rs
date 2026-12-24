//! Queries that the shared records leave out: the ones written in an object are
//! read here, and the rest are reported as unread.
use super::RULE_ID;
use crate::lock_reason::is_unresolved_call;
use crate::unread::start_may;
use no_mistakes_postgres_engine::embedded::column_write_may_start;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy;
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlLocationDemand;
use no_mistakes_postgres_sql::statements::StatementPolicySources;
use no_mistakes_rule_kernel::finding::RuleFinding;

/// The statements of each `{ text, values }` query.
pub fn written_statements(embedded: &EmbeddedSqlFileFacts) -> Vec<SqlStatementFileFacts> {
    let (call_spans, calls): (Vec<_>, Vec<_>) = (embedded.call_spans.iter().enumerate())
        .filter_map(|(index, &span)| Some((span, embedded.read_object_query(index)?.0)))
        .unzip();
    if calls.is_empty() {
        return Vec::new();
    }
    let mut imported_call_lines = no_mistakes_postgres_engine::fx::FxHashMap::default();
    for span in &call_spans {
        let arms = embedded.object_queries.get(span).into_iter();
        let lines: Vec<_> = arms
            .flat_map(|query| &query.arms)
            .flat_map(|arm| arm.lines.iter().copied())
            .collect();
        if !lines.is_empty() {
            imported_call_lines.insert(*span, lines);
        }
    }
    let read = EmbeddedSqlFileFacts {
        imported_call_lines,
        path: embedded.path.clone(),
        calls,
        call_spans,
        ..Default::default()
    };
    let policy = StatementPolicySources {
        collect_json_writes: true,
        ..Default::default()
    };
    embedded_call_facts_with_policy(&read, false, false, SqlLocationDemand::None, policy)
}

/// One finding for each query that was not read and may write a column.
pub fn unread_findings<'a>(
    file: &'a str,
    embedded: &'a EmbeddedSqlFileFacts,
) -> impl Iterator<Item = RuleFinding> + 'a {
    embedded
        .calls
        .iter()
        .zip(&embedded.call_spans)
        .enumerate()
        .filter(|(index, (call, &span))| {
            let read = embedded.read_object_query(*index);
            let query = read.as_ref().map_or(*call, |(read, _)| read);
            (is_unresolved_call(query) || query.is_unanalyzable())
                && start_may(call, None, embedded, span, column_write_may_start)
        })
        .map(move |(_, (call, _))| {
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
