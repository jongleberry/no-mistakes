//! Queries that the shared records leave out: the ones written in an object are
//! read here, and the rest are reported as unread.
use super::RULE_ID;
use crate::lock_reason::is_unresolved_call;
use crate::unread::{start_may, templates};
use no_mistakes_postgres_engine::embedded::CallSqlFragment;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlLocationDemand;
use no_mistakes_postgres_sql::statements::StatementPolicySources;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod json_columns;
mod written;
pub use json_columns::JsonColumns;
use written::may_write_json;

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

/// Whether `piece` is written in the call at `span` and is not appended to it. A
/// variable or a helper's result may have been appended to since.
fn written_in(piece: &CallSqlFragment, span: (u32, u32)) -> bool {
    piece.append_site.is_none()
        && !piece.deferred_append
        && piece.span.0 >= span.0
        && piece.span.1 <= span.1
}

/// The whole template of a call whose text was cut at a helper that was not found.
fn whole_text<'a>(
    call: &EmbeddedSqlCall,
    embedded: &'a EmbeddedSqlFileFacts,
    span: (u32, u32),
) -> Option<&'a str> {
    let elsewhere = embedded.object_queries.contains_key(&span)
        || embedded.query_starts.contains_key(&span)
        || !call.variants.is_empty();
    let cut = call.sql_text.as_deref().filter(|_| !elsewhere)?;
    let pieces = embedded.call_fragments.get(&span)?;
    let mut whole = templates(pieces);
    let piece = whole.next().filter(|_| whole.next().is_none())?;
    let same =
        pieces.iter().all(|piece| written_in(piece, span)) && piece.sql.starts_with(cut.trim_end());
    same.then_some(piece.sql.as_str())
}

/// Whether text may follow the templates that are known.
fn may_continue(call: &EmbeddedSqlCall, embedded: &EmbeddedSqlFileFacts, span: (u32, u32)) -> bool {
    let arms = (embedded.object_queries.get(&span).into_iter()).flat_map(|query| &query.arms);
    let mut pieces = (embedded.call_fragments.get(&span).into_iter().flatten())
        .chain(arms.clone().flat_map(|arm| &arm.fragments));
    let mut calls = arms.map(|arm| &arm.call).chain([call]);
    embedded.query_starts.contains_key(&span)
        || calls.any(|call| call.sql_text.is_some())
        || pieces.any(|piece| !written_in(piece, span))
}

/// Whether an appended piece ends the statement and starts one that may write JSON.
fn appends_json_write(
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
    columns: &JsonColumns<'_>,
) -> bool {
    let arms = (embedded.object_queries.get(&span).into_iter()).flat_map(|query| &query.arms);
    let shared = embedded.call_fragments.get(&span).into_iter();
    let mut lists = shared.chain(arms.map(|arm| &arm.fragments));
    lists.any(|pieces| {
        let appended =
            |piece: &CallSqlFragment| piece.append_site.is_some() || piece.deferred_append;
        let mut after = pieces.iter().filter(|piece| appended(piece)).peekable();
        while let Some(piece) = after.next() {
            let Some((_, rest)) = piece.sql.split_once(';') else {
                continue;
            };
            // A `;` at the end starts a statement only when another piece follows.
            let more = after.peek().is_some();
            if (more || !rest.trim().is_empty()) && may_write_json(rest, true, columns) {
                return true;
            }
        }
        false
    })
}

fn may_hold_json_write(
    call: &EmbeddedSqlCall,
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
    columns: &JsonColumns<'_>,
) -> bool {
    if appends_json_write(embedded, span, columns) {
        return true;
    }
    if let Some(text) = whole_text(call, embedded, span) {
        return may_write_json(text, false, columns);
    }
    let open = may_continue(call, embedded, span);
    start_may(call, None, embedded, span, |known| {
        may_write_json(known, open, columns)
    })
}

/// One finding for each query that was not read and may write JSON into a column.
pub fn unread_findings<'a>(
    file: &'a str,
    embedded: &'a EmbeddedSqlFileFacts,
    columns: &'a JsonColumns<'a>,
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
                && may_hold_json_write(call, embedded, span, columns)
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
