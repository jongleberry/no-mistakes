//! Queries that the shared records leave out: the ones written in an object are
//! read here, and the rest are reported as unread.
use super::RULE_ID;
use crate::lock_reason::is_unresolved_call;
use crate::unread::text_may;
use no_mistakes_postgres_engine::embedded::CallSqlFragment;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlLocationDemand;
use no_mistakes_postgres_sql::statements::{SqlFactSite, StatementPolicySources};
use no_mistakes_rule_kernel::finding::RuleFinding;

mod json_columns;
mod written;
pub use json_columns::JsonColumns;
use written::may_write_json;

/// The statements of each `{ text, values }` query.
pub fn written_statements(embedded: &EmbeddedSqlFileFacts) -> Vec<SqlStatementFileFacts> {
    let mut call_indices = Vec::new();
    let mut call_spans = Vec::new();
    let mut calls = Vec::new();
    for (index, &span) in embedded.call_spans.iter().enumerate() {
        if let Some((call, _)) = embedded.read_object_query(index) {
            call_indices.push(index);
            call_spans.push(span);
            calls.push(call);
        }
    }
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
    let mut facts =
        embedded_call_facts_with_policy(&read, false, false, SqlLocationDemand::None, policy);
    for fact in &mut facts {
        if let Some(locations) = &mut fact.variant_locations {
            if let Some(&original_index) = call_indices.get(locations.call_index) {
                locations.call_index = original_index;
            }
        }
    }
    facts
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

fn advice(
    call: &EmbeddedSqlCall,
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
    columns: &JsonColumns<'_>,
) -> Option<&'static str> {
    if appends_json_write(embedded, span, columns) {
        return Some(
            "Pass statements separated by a semicolon to the executor as separate literals.",
        );
    }
    let starts = embedded.query_starts.get(&span).map(Vec::as_slice);
    if matches!(starts, Some([start]) if start.bind_rows_only) {
        return None;
    }
    let mut guidance = written::UNKNOWN;
    let unread = text_may(call, None, embedded, span, |text, open| {
        let Some(reason) = written::write_advice(text, open, columns) else {
            return false;
        };
        guidance = reason;
        true
    });
    unread.then_some(guidance)
}

/// One finding for each query that was not read and may write JSON into a column.
pub fn unread_findings<'a>(
    file: &'a str,
    embedded: &'a EmbeddedSqlFileFacts,
    columns: &'a JsonColumns<'a>,
) -> impl Iterator<Item = ((u32, u32), RuleFinding)> + 'a {
    embedded
        .calls
        .iter()
        .zip(&embedded.call_spans)
        .enumerate()
        .filter_map(move |(index, (call, &span))| {
            if !call_is_unread(embedded, index, call) {
                return None;
            }
            let guidance = advice(call, embedded, span, columns)?;
            let line = call.line.max(1) as usize;
            Some((
                span,
                unread_finding(file, line, "executor SQL could not be resolved", guidance),
            ))
        })
}

fn call_is_unread(
    embedded: &EmbeddedSqlFileFacts,
    call_index: usize,
    call: &EmbeddedSqlCall,
) -> bool {
    let read = embedded.read_object_query(call_index);
    let query = read.as_ref().map_or(call, |(read, _)| read);
    is_unresolved_call(query) || query.is_unanalyzable()
}

pub fn unknown_explain_sites<'a>(
    file: &'a str,
    embedded: Option<&'a EmbeddedSqlFileFacts>,
    statement: &'a SqlStatementFileFacts,
) -> impl Iterator<Item = (SqlFactSite, RuleFinding)> + 'a {
    statement
        .unknown_explain_sites()
        .filter_map(move |(site, line, may_write)| {
            if !may_write {
                return None;
            }
            let reported = embedded
                .zip(statement.variant_locations.as_ref())
                .is_some_and(|(embedded, loc)| {
                    embedded
                        .calls
                        .get(loc.call_index)
                        .is_some_and(|call| call_is_unread(embedded, loc.call_index, call))
                });
            (!reported).then(|| {
                (
                    site,
                    unread_finding(
                        file,
                        line,
                        "EXPLAIN options could not be statically evaluated",
                        "Use explicit EXPLAIN options with known values.",
                    ),
                )
            })
        })
}

fn unread_finding(file: &str, line: usize, reason: &str, guidance: &str) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: cannot verify {RULE_ID} ({reason}). {guidance} Suppress with `// no-mistakes-disable-next-line {RULE_ID}: reason` or set options.unanalyzable to ignore."
        ),
        import: None,
        target: Some("unanalyzable".to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
