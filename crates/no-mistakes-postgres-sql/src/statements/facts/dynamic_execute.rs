use crate::parse::PreparedSql;
use crate::statement_facts::SqlStatementFileFacts;
use crate::types::SqlUnanalyzableStatement;
use sqlparser::keywords::Keyword;
use std::cell::Cell;
use std::collections::BTreeSet;

const MAX_DYNAMIC_EXECUTE_DEPTH: u8 = 16;

thread_local! {
    static DYNAMIC_EXECUTE_DEPTH: Cell<u8> = const { Cell::new(0) };
}

pub(super) fn project(sql: &str, prepared_sql: &PreparedSql<'_>, out: &mut SqlStatementFileFacts) {
    if (prepared_sql.keyword_is_absent(Keyword::DO)
        && prepared_sql.keyword_is_absent(Keyword::EXECUTE))
        || !contains_ascii_case_insensitive(sql.as_bytes(), b"execute")
    {
        return;
    }
    let depth = DYNAMIC_EXECUTE_DEPTH.with(Cell::get);
    if depth >= MAX_DYNAMIC_EXECUTE_DEPTH {
        out.dynamic_execute_parse_failures
            .push(unrecovered_execute(1, 1, 1, 0, false));
        return;
    }
    for dynamic in crate::migration::dynamic::extract(sql) {
        if dynamic.stored_routine || dynamic.unreachable || dynamic.query_payload {
            continue;
        }
        let (_, exec_col) = dynamic.execution_position(sql);
        let col = exec_col.max(1);
        DYNAMIC_EXECUTE_DEPTH.with(|cell| cell.set(depth + 1));
        let inner = super::super::extract_sql_statement_facts(&dynamic.sql);
        DYNAMIC_EXECUTE_DEPTH.with(|cell| cell.set(depth));

        let total_inner_inserts = inner.inserts.len() + inner.dynamic_execute_inserts.len();
        if !dynamic.concrete {
            let insert_count = inner.insert_keyword_count.max(total_inner_inserts);
            if insert_count > 0 {
                out.dynamic_execute_parse_failures.push(unrecovered_execute(
                    dynamic.source_line(1).max(1),
                    col,
                    insert_count,
                    0,
                    false,
                ));
            }
            continue;
        }

        let recovered_inserts = inner.inserts.len();
        for mut insert in inner
            .inserts
            .into_iter()
            .chain(inner.dynamic_execute_inserts)
        {
            insert.line = dynamic.source_line(insert.line).max(1);
            insert.column = col;
            out.dynamic_execute_inserts.push(insert);
        }
        for mut trigger in inner
            .triggers
            .into_iter()
            .chain(inner.dynamic_execute_triggers)
        {
            if dynamic.executed || !trigger.removed {
                trigger.line = dynamic.source_line(trigger.line).max(1);
                trigger.column = col;
                out.dynamic_execute_triggers.push(trigger);
            }
        }
        for mut failure in inner.dynamic_execute_parse_failures {
            failure.line = dynamic.source_line(failure.line).max(1);
            failure.column = col;
            failure.procedural_body = true;
            out.dynamic_execute_parse_failures.push(failure);
        }
        if inner.parse_failed {
            if !inner.parse_failures.is_empty() {
                for mut failure in inner.parse_failures {
                    failure.line = dynamic.source_line(failure.line).max(1);
                    failure.column = col;
                    failure.procedural_body = true;
                    out.dynamic_execute_parse_failures.push(failure);
                }
            } else if inner.insert_keyword_count > recovered_inserts {
                out.dynamic_execute_parse_failures.push(unrecovered_execute(
                    dynamic.source_line(inner.origin_line.max(1)).max(1),
                    col,
                    inner.insert_keyword_count,
                    recovered_inserts,
                    inner.has_top_level_not_exists,
                ));
            }
        }
    }
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

fn unrecovered_execute(
    line: usize,
    column: usize,
    insert_keyword_count: usize,
    recovered_insert_count: usize,
    has_top_level_not_exists: bool,
) -> SqlUnanalyzableStatement {
    SqlUnanalyzableStatement {
        line,
        error_line: None,
        column,
        head: "EXECUTE".to_string(),
        ratchet_text: String::new(),
        valid_unsupported: false,
        unsupported_index: None,
        procedural_body: true,
        beside_unread: false,
        source_order: Vec::new(),
        insert_keyword_count,
        recovered_insert_count,
        has_top_level_not_exists,
        schema_unanalyzable: false,
        rolled_back_for_replay: false,
        statement_unanalyzable: true,
        cascade_drop: false,
        drop_routine: false,
        restricted_routine_schemas: None::<(Option<String>, BTreeSet<String>)>,
        preserves_table_presence: false,
        unknown_explain_may_write: None,
        column_scope: Default::default(),
    }
}

#[cfg(test)]
#[path = "dynamic_execute_tests.rs"]
mod dynamic_execute_tests;
