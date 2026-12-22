use super::{project, DYNAMIC_EXECUTE_DEPTH, MAX_DYNAMIC_EXECUTE_DEPTH};
use crate::parse::PreparedSql;
use crate::statements::extract_sql_statement_facts;
use std::cell::Cell;

#[test]
fn projects_nested_literal_execute_into_isolated_idempotent_insert_fields() {
    let nested_sql = "DO $$
         BEGIN
           EXECUTE 'CREATE TRIGGER dyn_guard BEFORE INSERT ON items FOR EACH ROW EXECUTE FUNCTION fn_guard()';
           EXECUTE $outer$
             DO $inner$
             BEGIN
               EXECUTE 'INSERT INTO items (id) VALUES (1)';
             END
             $inner$;
           $outer$;
         END
         $$;";
    let facts = extract_sql_statement_facts(nested_sql);
    assert!(facts.triggers.is_empty());
    assert!(facts.inserts.is_empty());
    assert_eq!(facts.dynamic_execute_triggers.len(), 1);
    assert_eq!(facts.dynamic_execute_triggers[0].name, "dyn_guard");
    assert_eq!(facts.dynamic_execute_triggers[0].line, 3);
    assert_eq!(facts.dynamic_execute_inserts.len(), 1);
    assert_eq!(facts.dynamic_execute_inserts[0].table, "items");
    assert!(facts.dynamic_execute_inserts[0].line >= 4);

    let nested_prepared = PreparedSql::new(nested_sql);
    let mut direct = Default::default();
    project(nested_sql, &nested_prepared, &mut direct);
    assert!(!direct.parse_failed);
    assert!(direct.parse_failures.is_empty());
    assert!(direct.inserts.is_empty());
    assert!(direct.triggers.is_empty());
    assert_eq!(direct.dynamic_execute_inserts.len(), 1);
    assert_eq!(direct.dynamic_execute_triggers.len(), 1);

    // Stored routines do not execute at migration time.
    let stored = extract_sql_statement_facts(
        "CREATE FUNCTION run_later() RETURNS void LANGUAGE plpgsql AS $$
         BEGIN
           EXECUTE 'INSERT INTO items (id) VALUES (1)';
         END
         $$;",
    );
    assert!(stored.inserts.is_empty());
    assert!(stored.dynamic_execute_inserts.is_empty());

    // Malformed literal EXECUTE stays isolated in dynamic_execute_parse_failures.
    let malformed_sql = "DO $$
         BEGIN
           EXECUTE 'INSERT INTO items (id) VALUES (';
         END
         $$;";
    let malformed = extract_sql_statement_facts(malformed_sql);
    assert!(malformed.inserts.is_empty());
    assert_eq!(malformed.dynamic_execute_parse_failures.len(), 1);
    let malformed_prepared = PreparedSql::new(malformed_sql);
    let mut malformed_direct = Default::default();
    project(malformed_sql, &malformed_prepared, &mut malformed_direct);
    assert!(!malformed_direct.parse_failed);
    assert!(malformed_direct.parse_failures.is_empty());
    assert_eq!(malformed_direct.dynamic_execute_parse_failures.len(), 1);

    // Depth guard fails closed in isolated dynamic_execute_parse_failures without stack overflow.
    let sql = "DO $$ BEGIN EXECUTE 'INSERT INTO items (id) VALUES (1)'; END $$;";
    let prepared = PreparedSql::new(sql);
    let mut capped = Default::default();
    DYNAMIC_EXECUTE_DEPTH.with(|cell| cell.set(MAX_DYNAMIC_EXECUTE_DEPTH));
    project(sql, &prepared, &mut capped);
    DYNAMIC_EXECUTE_DEPTH.with(|cell| cell.set(0));
    assert_eq!(DYNAMIC_EXECUTE_DEPTH.with(Cell::get), 0);
    assert!(!capped.parse_failed);
    assert!(capped.parse_failures.is_empty());
    assert_eq!(capped.dynamic_execute_parse_failures.len(), 1);
}
