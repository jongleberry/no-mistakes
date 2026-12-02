use super::record;
use crate::parse::unicode::tokenize_raw_unicode;

#[test]
fn reports_ast_statement_kinds_inside_atomic_bodies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/rules/postgres-statement-kinds/atomic-ast-kinds.sql"
    ));
    let mut kinds = Vec::new();
    record(&tokenize_raw_unicode(sql), false, &mut kinds);
    let sites: Vec<_> = kinds
        .iter()
        .map(|kind| (kind.line, kind.kind.as_str()))
        .collect();
    assert_eq!(
        sites,
        [
            (3, "CREATE TABLE"),
            (4, "ALTER TABLE"),
            (5, "CREATE INDEX"),
            (6, "CREATE VIEW"),
            (7, "TRUNCATE"),
            (8, "DROP INDEX"),
            (9, "DROP VIEW"),
            (10, "DROP VIEW"),
            (11, "START TRANSACTION"),
            (12, "COMMIT"),
            (13, "ROLLBACK"),
            (14, "ROLLBACK"),
            (15, "SAVEPOINT"),
            (16, "ROLLBACK TO SAVEPOINT"),
            (17, "RELEASE SAVEPOINT"),
        ]
    );
}
