use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions, TrustedSqlTag};
use std::path::Path;

#[test]
fn spliced_names_keep_table_and_column_choices_correlated() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-test-state-mutation/fixture/spliced-names/tests/spliced.test.ts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
        TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        },
    ]);
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let sql: Vec<_> = facts.calls[0]
        .variants
        .iter()
        .map(|variant| variant.sql_text.as_str())
        .collect();
    assert_eq!(
        sql,
        [
            "SELECT status, result IS NOT NULL AS has_result FROM runs_a WHERE id = sql_placeholder_1",
            "SELECT status, output IS NOT NULL AS has_result FROM runs_b WHERE id = sql_placeholder_1",
        ]
    );
}
