//! SQL passed to configured named executors, recovered by the shared embedded walk.
use super::chains::{source_line, widen_sql};
use super::{TemplateRelation, TemplateRelationFacts, Unresolved};
use crate::embedded::{EmbeddedSqlFileFacts, EmbeddedSqlKind, EmbeddedSqlSourcePosition};
use crate::executed_source::output::only_value_binds;
use no_mistakes_postgres_sql::template_relations::{
    sql_partial_relations, sql_statement_relations, SqlTemplateRelations,
};
use std::collections::HashSet;

pub(super) fn read(
    embedded: &EmbeddedSqlFileFacts,
    trusted_arg_calls: &HashSet<u32>,
    facts: &mut TemplateRelationFacts,
) {
    for (call, &span) in embedded.calls.iter().zip(&embedded.call_spans) {
        if trusted_arg_calls.contains(&span.0) {
            continue;
        }
        if !call.variants.is_empty() {
            if call.variants_truncated() || call.forms_limit_exceeded {
                facts
                    .unresolved
                    .insert((call.line, Unresolved::UnreadArgument));
            }
            for variant in &call.variants {
                let complete = !variant.variants_truncated
                    && is_complete(&variant.sql_text, &variant.recovered_placeholder_positions);
                read_sql(
                    &variant.sql_text,
                    call.line,
                    &variant.sql_source_positions,
                    complete,
                    facts,
                );
            }
            continue;
        }
        let Some(sql) = call.sql_text.as_deref() else {
            facts
                .unresolved
                .insert((call.line, Unresolved::UnreadArgument));
            continue;
        };
        let complete = call.kind != EmbeddedSqlKind::Dynamic
            && !call.forms_limit_exceeded
            && is_complete(sql, &call.recovered_placeholder_positions);
        read_sql(sql, call.line, &call.sql_source_positions, complete, facts);
    }
    for &line in &embedded.unread_executor_lines {
        facts.unresolved.insert((line, Unresolved::UnreadArgument));
    }
}

fn is_complete(sql: &str, positions: &[(u32, u32)]) -> bool {
    positions.is_empty() || only_value_binds(Some(sql), positions)
}

fn read_sql(
    sql: &str,
    call_line: u32,
    positions: &[EmbeddedSqlSourcePosition],
    complete: bool,
    facts: &mut TemplateRelationFacts,
) {
    let (sql, positions, had_sentinel) = widen_sql(sql, positions);
    let complete = complete && !had_sentinel;
    if complete {
        match sql_statement_relations(&sql) {
            Some(found) => {
                insert_rows(found, call_line, &positions, true, facts);
            }
            None => {
                facts
                    .unresolved
                    .insert((call_line, Unresolved::UnparsedTemplate));
                if let Some(found) = sql_partial_relations(&sql) {
                    insert_rows(found, call_line, &positions, false, facts);
                }
            }
        }
    } else {
        facts
            .unresolved
            .insert((call_line, Unresolved::UnreadArgument));
        if let Some(found) = sql_partial_relations(&sql) {
            insert_rows(found, call_line, &positions, false, facts);
        }
    }
}

fn insert_rows(
    found: SqlTemplateRelations,
    call_line: u32,
    positions: &[EmbeddedSqlSourcePosition],
    full: bool,
    facts: &mut TemplateRelationFacts,
) {
    let line_of = |line, column| source_line(positions, call_line, line, column);
    for relation in found.relations {
        facts.relations.insert(TemplateRelation {
            line: line_of(relation.line, relation.column),
            schema: relation.schema,
            name: relation.name,
            access: relation.access,
        });
    }
    for (qualifier, line, column) in found.qualifiers {
        facts.qualifiers.insert((line_of(line, column), qualifier));
    }
    if full && found.unread_statement {
        facts
            .unresolved
            .insert((call_line, Unresolved::UnreadStatement));
    }
}
