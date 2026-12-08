use super::Event;

fn opaque_events(sql: &str) -> Vec<bool> {
    let facts = crate::migration::extract_migration_facts(sql);
    assert!(facts.unanalyzable_statements.is_empty(), "{sql}: {facts:?}");
    facts
        .definition_events
        .into_iter()
        .filter_map(|event| match event {
            Event::OpaqueExecution {
                can_end_transaction,
            } => Some(can_end_transaction),
            _ => None,
        })
        .collect()
}

#[test]
fn non_opaque_syntax_and_from_set_config_respect_session_neutral_rules() {
    assert_eq!(
        opaque_events(
            "SELECT CURRENT_TIMESTAMP, CURRENT_DATE, CURRENT_TIME, LOCALTIME, LOCALTIMESTAMP;
             SELECT ARRAY(SELECT 1);
             CREATE TABLE public.empty_copy AS SELECT public.f() WITH NO DATA;
             SELECT * FROM set_config('work_mem', '64MB', false);
             SELECT * FROM LATERAL set_config('work_mem', '64MB', false);
             SELECT \"nextval\"('public.items_seq');"
        ),
        Vec::<bool>::new()
    );
}

#[test]
fn opaque_subqueries_table_set_config_and_quoted_forms_emit_expected_flag() {
    assert_eq!(
        opaque_events(
            "SELECT ARRAY(SELECT public.f());
             CREATE TABLE public.copied AS SELECT public.f() WITH DATA;
             SELECT * FROM pg_catalog.set_config(lower('SEARCH_PATH'), 'tenant', false);
             SELECT * FROM LATERAL pg_catalog.set_config(lower('SEARCH_PATH'), 'tenant', false);
             SELECT \"NextVal\"('public.items_seq');
             SELECT \"coalesce\"(1, 2);
             EXECUTE stmt;
             CALL public.refresh();"
        ),
        vec![false, false, false, false, false, false, false, true]
    );
}
