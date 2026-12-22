use super::{project, DYNAMIC_EXECUTE_DEPTH, MAX_DYNAMIC_EXECUTE_DEPTH};
use crate::parse::PreparedSql;
use crate::statements::extract_sql_statement_facts;
use std::cell::Cell;

#[test]
fn projects_nested_literal_execute_inserts_triggers_and_parse_failures() {
    let facts = extract_sql_statement_facts(
        "DO $$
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
         $$;",
    );
    assert_eq!(facts.triggers.len(), 1);
    assert_eq!(facts.triggers[0].name, "dyn_guard");
    assert_eq!(facts.triggers[0].line, 3);
    assert_eq!(facts.inserts.len(), 1);
    assert_eq!(facts.inserts[0].table, "items");
    assert!(facts.inserts[0].line >= 4);

    // Stored routines do not execute at migration time.
    let stored = extract_sql_statement_facts(
        "CREATE FUNCTION run_later() RETURNS void LANGUAGE plpgsql AS $$
         BEGIN
           EXECUTE 'INSERT INTO items (id) VALUES (1)';
         END
         $$;",
    );
    assert!(stored.inserts.is_empty());

    // Malformed literal EXECUTE propagates parse failure.
    let malformed = extract_sql_statement_facts(
        "DO $$
         BEGIN
           EXECUTE 'INSERT INTO items (id) VALUES (';
         END
         $$;",
    );
    assert!(malformed.parse_failed);
    assert!(!malformed.parse_failures.is_empty());

    // Depth guard fails closed without stack overflow.
    let sql = "DO $$ BEGIN EXECUTE 'INSERT INTO items (id) VALUES (1)'; END $$;";
    let prepared = PreparedSql::new(sql);
    let mut capped = Default::default();
    DYNAMIC_EXECUTE_DEPTH.with(|cell| cell.set(MAX_DYNAMIC_EXECUTE_DEPTH));
    project(sql, &prepared, &mut capped);
    DYNAMIC_EXECUTE_DEPTH.with(|cell| cell.set(0));
    assert_eq!(DYNAMIC_EXECUTE_DEPTH.with(Cell::get), 0);
    assert!(capped.parse_failed);
    assert_eq!(capped.parse_failures.len(), 1);
}
