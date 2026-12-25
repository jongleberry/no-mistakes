use super::{may_write_json, JsonColumns};
use no_mistakes_postgres_engine::SchemaCatalog;

const CATALOG: &str = r#"{"formatVersion": 2, "coverage": "complete", "schema": "public",
    "tables": {
        "articles": {"columns": {"id": {"dataType": "bigint"}, "title": {"dataType": "text"}}},
        "events": {"columns": {
            "id": {"dataType": "bigint"},
            "name": {"dataType": "character varying(40)"},
            "payload": {"dataType": "jsonb"},
            "history": {"dataType": "jsonb[]"},
            "details": {"dataType": "event_details"}
        }},
        "imports": {}
    }}"#;

/// `?` stands for a value that was not read.
fn judge(sql: &str, open: bool) -> bool {
    let catalog = SchemaCatalog::from_json(CATALOG).unwrap();
    let known = sql.replace('?', "sql_placeholder_1");
    may_write_json(&known, open, &JsonColumns::new(Some(&catalog)))
}

#[track_caller]
fn check(cases: &[&str], open: bool, expected: bool) {
    for sql in cases {
        assert_eq!(judge(sql, open), expected, "open: {open}, {sql}");
    }
}

#[test]
fn a_write_without_a_json_column_is_quiet() {
    let closed = [
        "UPDATE articles SET ?",
        "UPDATE ONLY public.articles AS a SET title = ? WHERE ?",
        "INSERT INTO articles ?",
        "INSERT INTO articles AS a (id) VALUES (?) ON CONFLICT ?",
        "MERGE INTO articles USING ? ON ? WHEN ?",
        "UPDATE events SET name = ? WHERE ?",
        "UPDATE events SET name = 'a' || ?, (id, name) = (SELECT ?) FROM ? WHERE ?",
        "UPDATE events SET name = CASE WHEN id IS DISTINCT FROM ? THEN ? ELSE ? END WHERE ?",
        "INSERT INTO events (id, \"name\") VALUES (?), ? RETURNING ?",
        "INSERT INTO events (id) SELECT id FROM articles WHERE ? ON CONFLICT (id) DO NOTHING",
        "INSERT INTO events (id) VALUES (?) ON CONFLICT (id) DO UPDATE SET name = ? RETURNING ?",
        "SET LOCAL statement_timeout = 0; UPDATE articles SET ?",
        "WITH a AS (SELECT ?), b(id) AS NOT MATERIALIZED (UPDATE articles SET ? RETURNING id) \
         SELECT * FROM b WHERE ?",
        "INSERT INTO articles (id) WITH a AS (SELECT ?) SELECT id FROM a",
        "WITH a AS (VALUES (?)) (SELECT id FROM a WHERE ?)",
        "WITH a AS ((SELECT 1) UNION (SELECT ?)) DELETE FROM articles",
        "UPDATE articles SET title = 1 WHERE ?; UPDATE articles SET id = 1",
        "UPDATE articles SET ? FROM a, b WHERE a.id = 1",
        "INSERT INTO articles (id, ?) VALUES ? ON CONFLICT (id) DO UPDATE SET title = ?",
        "MERGE INTO articles USING ? ON ? WHEN MATCHED THEN UPDATE SET title = ?, id = 2 \
         WHEN NOT MATCHED THEN INSERT (id, title) VALUES (?)",
        "UPDATE events SET id = id * ?, name = ARRAY[1, ?] WHERE at > now() - INTERVAL ?",
    ];
    check(&closed, false, false);
    check(&["UPDATE events SET name = ? WHERE id = 1"], true, false);
    check(
        &["INSERT INTO events (id) VALUES (1) RETURNING id"],
        true,
        false,
    );
}

#[test]
fn a_write_that_may_reach_a_json_column_advises() {
    let closed = [
        "",
        "?",
        "? articles SET title = 1",
        "WITH a AS (?) SELECT id FROM a",
        "WITH a AS (SELECT 1), b AS (?) DELETE FROM articles",
        "WITH a AS (WITH b AS (?) SELECT id FROM b) SELECT id FROM a",
        "WITH a AS (SELECT 1)",
        "UPDATE articles SET title = 1 WHERE ?; UPDATE events SET payload = 1",
        "UPDATE ? SET title = 1",
        "UPDATE articles_? SET title = 1",
        "UPDATE missing SET title = ?",
        "UPDATE imports SET id = 1; DELETE FROM ?",
        "UPDATE events ? SET name = 1",
        "UPDATE events SET ?",
        "UPDATE events SET ? = 1",
        "UPDATE events SET name = 1, ?",
        "UPDATE events SET name = 1 ?",
        "UPDATE events SET payload = ?",
        "UPDATE events SET history = ?",
        "UPDATE events SET details = ?",
        "UPDATE events SET details.id = ?",
        "UPDATE events SET missing = ?",
        // The catalog may not have every migration.
        "UPDATE articles SET missing = ?",
        "UPDATE articles SET ?, missing = 1",
        "UPDATE articles SET (id, missing) = (SELECT ?)",
        "UPDATE articles SET missing.id = ?",
        "INSERT INTO articles (id, missing) VALUES (?)",
        "INSERT INTO articles (id) VALUES ? ON CONFLICT (id) DO UPDATE SET missing = 1",
        "MERGE INTO articles USING ? ON ? WHEN MATCHED THEN UPDATE SET missing = 1",
        "MERGE INTO articles USING ? ON ? WHEN MATCHED THEN UPDATE SET title = 'a' \
         WHEN NOT MATCHED THEN INSERT (id, missing) VALUES (1, 2)",
        "INSERT INTO events (id) SELECT * ?",
        "UPDATE events SET (id, payload) = (SELECT ?)",
        "INSERT ? VALUES (1)",
        "INSERT INTO ? (id) VALUES (1)",
        "INSERT INTO events ?",
        "INSERT INTO events VALUES (?)",
        "INSERT INTO events (?) VALUES (1)",
        "INSERT INTO events (id, payload) VALUES (?)",
        "INSERT INTO events (id) VALUES (1) ?",
        "INSERT INTO events (id) VALUES (1) ON CONFLICT ?",
        "INSERT INTO events (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET payload = ?",
        "MERGE INTO events USING ? ON ? WHEN ?",
        "WITH ? SELECT 1",
        "WITH a AS (UPDATE events SET ?) SELECT 1",
        "WITH a AS (SELECT 1), ? SELECT 1",
        "WITH a AS (SELECT 1) ?",
        "INSERT INTO articles (id) WITH a AS (UPDATE events SET ? RETURNING id) SELECT id FROM a",
        "UPDATE articles SET ?; UPDATE events SET ?",
        "EXPLAIN UPDATE articles SET ?",
        "UPDATE events SET name = 'a",
        "UPDATE events SET name = (?",
    ];
    check(&closed, false, true);
}

#[test]
fn text_that_may_follow_can_hold_another_assignment() {
    let cases = [
        "UPDATE events SET name = 1",
        "INSERT INTO events (id) VALUES (1)",
        "INSERT INTO events (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET name = 1",
        "SET LOCAL statement_timeout = 0;",
    ];
    check(&cases, false, false);
    check(&cases, true, true);
}

#[test]
fn without_a_catalog_every_column_may_hold_json() {
    let columns = JsonColumns::new(None);
    let write = "UPDATE articles SET title = sql_placeholder_1";
    assert!(may_write_json(write, false, &columns));
    assert!(!may_write_json("DELETE FROM articles", true, &columns));
}

#[test]
fn migrations_say_which_columns_are_json() {
    let sql = include_str!(
        "../../../../../../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/db/001_tables.sql"
    );
    let facts = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let state = no_mistakes_postgres_engine::SchemaState::from_named_files(&[("db/1.sql", &facts)]);
    for schema in [None, Some("public")] {
        let catalog = SchemaCatalog::from_schema_state(&state, schema).unwrap();
        let columns = JsonColumns::new(Some(&catalog));
        assert!(columns.table_has_none("articles"), "{schema:?}");
        // An enum cannot hold JSON.
        assert!(columns.table_has_none("public.bookings"), "{schema:?}");
        assert!(!columns.table_has_none("events"), "{schema:?}");
        assert!(!columns.table_has_none("audit.articles"), "{schema:?}");
        assert!(!columns.may_hold("events", "Account_ID"), "{schema:?}");
        assert!(columns.may_hold("events", "payload"), "{schema:?}");
        // `note` is a domain over `jsonb`.
        assert!(columns.may_hold("events", "remark"), "{schema:?}");
        assert!(columns.may_hold("events", "\"Account_ID\""), "{schema:?}");
    }
}

#[test]
fn a_name_that_two_schemas_share_is_not_known() {
    let sql = include_str!(
        "../../../../../../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/shared-name.sql"
    );
    let facts = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let state = no_mistakes_postgres_engine::SchemaState::from_named_files(&[("db/1.sql", &facts)]);
    let catalog = SchemaCatalog::from_schema_state(&state, None).unwrap();
    let columns = JsonColumns::new(Some(&catalog));
    assert!(!columns.table_has_none("entries"));
    assert!(columns.table_has_none("public.entries"));
    assert!(!columns.table_has_none("audit.entries"));
}

#[test]
fn a_column_that_the_catalog_leaves_out_may_hold_json() {
    use no_mistakes_postgres_engine::catalog::supplement::{
        supplement_from_value, CatalogTreatment,
    };
    let sql = "CREATE TABLE notes (id bigint, body text);";
    let facts = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let state = no_mistakes_postgres_engine::SchemaState::from_named_files(&[("db/1.sql", &facts)]);
    for (observed, none) in [("text", true), ("jsonb", false)] {
        let database = serde_json::json!({
            "formatVersion": 2, "coverage": "complete", "schema": "public",
            "tables": {"notes": {"indexes": {}, "columns": {
                "id": {"dataType": "bigint", "nullable": true, "ordinalPosition": 1},
                "body": {"dataType": observed, "nullable": true, "ordinalPosition": 2}
            }}}
        });
        let supplement = supplement_from_value(&state, Some("public"), database).unwrap();
        let catalog = supplement.project(CatalogTreatment::Skip).unwrap();
        assert_eq!(catalog.skipped().omits_columns(), !none, "{observed}");
        assert!(catalog.has_column_inventory("notes"), "{observed}");
        let columns = JsonColumns::new(Some(&catalog));
        assert_eq!(columns.table_has_none("notes"), none, "{observed}");
    }
}
