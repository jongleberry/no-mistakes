use super::text_parses_as_sql_statements;

#[test]
fn reports_valid_postgres_statements_and_template_holes() {
    for sql in [
        "SELECT id FROM users",
        "DELETE FROM users WHERE id = __nm_hole_1",
        "INSERT INTO users (id) VALUES (1)",
        "UPDATE users SET name = 1",
        "SELECT 1",
        "SELECT now()",
        "SELECT true",
        "SELECT current_timestamp",
        "SELECT current_user",
        "SELECT $1",
        "SELECT __nm_hole_1 FROM users",
        "SELECT id FROM __nm_hole_1",
        "SELECT id FROM users LIMIT __nm_hole_1 OFFSET __nm_hole_2",
        "SELECT id FROM users WHERE id = __nm_hole_1::uuid",
        "SELECT * FROM users WHERE name = '__nm_hole_1'",
        "-- leading comment\nSELECT id FROM users",
        "/* block comment */ SELECT 1",
        "BEGIN;",
        "BEGIN TRANSACTION",
        "-- tx\nBEGIN",
        "START TRANSACTION",
        "TRUNCATE users",
        "CREATE TABLE items (id int)",
        "SET timezone = 'UTC'",
        "VALUES (1)",
        "CALL refresh_stats()",
        "EXPLAIN SELECT 1",
        "SELECT 1; SELECT 2",
        "WITH cte AS (SELECT 1) SELECT id FROM cte",
    ] {
        assert!(
            text_parses_as_sql_statements(sql),
            "expected SQL to be reported: {sql:?}"
        );
    }
}

#[test]
fn ignores_prose_comments_and_non_postgres_short_forms() {
    for text in [
        "",
        "   ",
        ";;;",
        "-- just a comment",
        "/* only a comment */",
        "Select a plan",
        "Select plan",
        "Select __nm_hole_1",
        "Select a __nm_hole_1",
        "Select all plans",
        "Select distinct plan",
        "Select one, two",
        "Select *",
        "Update your profile",
        "Delete your account",
        "Insert a record",
        "Create a new item",
        "Drop a file",
        "Alter your settings",
        "Copy link",
        "Explain plan",
        "Call support",
        "Load data",
        "Show",
        "begin",
        "commit",
        "end",
        "rollback",
        "abort",
        "analyze",
        "vacuum",
        "__nm_hole_1",
        "hello world",
    ] {
        assert!(
            !text_parses_as_sql_statements(text),
            "expected prose/non-SQL to stay quiet: {text:?}"
        );
    }
}
