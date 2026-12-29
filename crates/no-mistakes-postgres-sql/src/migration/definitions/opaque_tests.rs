use super::{opaque::calls_opaque_function, Event};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

fn opaque_events(sql: &str) -> Vec<bool> {
    let facts = crate::migration::extract_migration_facts(sql);
    assert!(facts.unanalyzable_statements.is_empty(), "{sql}: {facts:?}");
    facts
        .definition_events
        .into_iter()
        .filter_map(|event| match event {
            Event::OpaqueExecution {
                can_end_transaction,
                ..
            } => Some(can_end_transaction),
            _ => None,
        })
        .collect()
}

fn parsed_opaque_calls(sql: &str) -> Vec<bool> {
    Parser::parse_sql(&PostgreSqlDialect {}, sql)
        .unwrap()
        .iter()
        .map(calls_opaque_function)
        .collect()
}

#[test]
fn non_opaque_syntax_and_from_set_config_respect_session_neutral_rules() {
    let sql = "SELECT CURRENT_TIMESTAMP, CURRENT_DATE, CURRENT_TIME, LOCALTIME, LOCALTIMESTAMP;
             SELECT ARRAY(SELECT 1);
             CREATE TABLE public.empty_copy AS SELECT public.f() WITH NO DATA;
             SELECT * FROM set_config('work_mem', '64MB', false);
             SELECT * FROM LATERAL set_config('work_mem', '64MB', false);
             SELECT \"nextval\"('public.items_seq');";
    assert_eq!(parsed_opaque_calls(sql), vec![false; 6]);
    assert_eq!(opaque_events(sql), Vec::<bool>::new());
}

#[test]
fn opaque_subqueries_table_set_config_and_quoted_forms_emit_expected_flag() {
    let sql = "SELECT ARRAY(SELECT public.f());
             CREATE TABLE public.copied AS SELECT public.f() WITH DATA;
             SELECT * FROM pg_catalog.set_config(lower('SEARCH_PATH'), 'tenant', false);
             SELECT * FROM LATERAL pg_catalog.set_config(lower('SEARCH_PATH'), 'tenant', false);
             SELECT \"NextVal\"('public.items_seq');
             SELECT \"coalesce\"(1, 2);
             EXECUTE stmt;
             CALL public.refresh();";
    assert_eq!(
        parsed_opaque_calls(sql),
        vec![true, true, true, true, true, true, false, false]
    );
    assert_eq!(
        opaque_events(sql),
        vec![false, false, false, false, false, false, false, true]
    );
}
