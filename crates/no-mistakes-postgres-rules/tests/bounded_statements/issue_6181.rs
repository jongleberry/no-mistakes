use super::offenders;
use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn static_projection_rejects_non_only_pk_lookup_on_inheritance_parent() {
    let ddl = std::fs::read_to_string(
        repo_root().join("fixtures/postgres/schema-state/edge-cases/inheritance_parent_keys.sql"),
    )
    .unwrap();
    let mut migration = extract_migration_facts(&ddl);
    migration.set_path(PathBuf::from("001_init.sql"));
    let state = SchemaState::from_named_files(&[("001_init.sql", &migration)]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let sql = std::fs::read_to_string(
        repo_root()
            .join("test-cases/rules/postgres-bounded-statements/issue-6181/fixture/queries.sql"),
    )
    .unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);

    let offending_lines: Vec<usize> = facts
        .bounds
        .iter()
        .filter(|fact| !offenders(fact, &catalog).is_empty())
        .map(|fact| fact.line)
        .collect();
    // Lines 2-6 are non-ONLY scans on inheritance parent `accounts`; line 17 is
    // `legacy_accounts () INHERITS (accounts)`, which does not inherit `accounts`'s PK.
    assert_eq!(offending_lines, vec![2, 3, 4, 5, 6, 17]);
}

#[test]
fn inherited_from_marks_parent_even_when_has_descendants_is_omitted() {
    let raw = std::fs::read_to_string(
        repo_root()
            .join("test-cases/rules/postgres-bounded-statements/issue-6181/fixture/schema.json"),
    )
    .unwrap();
    let mut parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
    parsed["tables"]["accounts"]
        .as_object_mut()
        .unwrap()
        .remove("hasDescendants");
    let catalog = SchemaCatalog::from_json(&parsed.to_string()).unwrap();

    assert!(catalog.has_inheritance_descendants("accounts"));
    assert!(catalog.unique_keys("accounts").is_empty());
    assert!(!catalog.unique_keys_for_scan("accounts", true).is_empty());
    assert!(!catalog.has_inheritance_descendants("events"));
    assert_eq!(catalog.unique_keys("events"), vec![vec!["id"]]);
}
