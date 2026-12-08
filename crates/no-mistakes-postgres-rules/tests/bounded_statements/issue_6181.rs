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

#[test]
fn schemaless_static_projection_still_guards_bare_inheritance_parent_scans() {
    let ddl = std::fs::read_to_string(
        repo_root().join("fixtures/postgres/schema-state/edge-cases/inheritance_parent_keys.sql"),
    )
    .unwrap();
    let mut migration = extract_migration_facts(&ddl);
    migration.set_path(PathBuf::from("001_init.sql"));
    let state = SchemaState::from_named_files(&[("001_init.sql", &migration)]);
    let catalog = SchemaCatalog::from_schema_state(&state, None).unwrap();
    let sql = "DELETE FROM accounts WHERE ctid = $1;\nSELECT id FROM accounts WHERE id = $1;\nDELETE FROM ONLY accounts WHERE ctid = $1;\nSELECT id FROM ONLY accounts WHERE id = $1;";
    let facts = extract_sql_statement_facts(sql);
    assert!(!facts.parse_failed);

    let offending_lines: Vec<usize> = facts
        .bounds
        .iter()
        .filter(|fact| !offenders(fact, &catalog).is_empty())
        .map(|fact| fact.line)
        .collect();
    assert_eq!(offending_lines, vec![1, 2]);
}

#[test]
fn views_over_inheritance_parents_stay_reportable_without_proving_key_bounds() {
    let raw = std::fs::read_to_string(
        repo_root()
            .join("test-cases/rules/postgres-bounded-statements/issue-6181/fixture/schema.json"),
    )
    .unwrap();
    let mut parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
    parsed["views"] = serde_json::json!({
        "account_view": {
            "columns": {
                "id": { "dataType": "uuid", "nullable": false, "ordinalPosition": 1 }
            },
            "materialized": false,
            "definition": "SELECT id FROM accounts"
        },
        "profile_accounts": {
            "columns": {
                "id": { "dataType": "uuid", "nullable": false, "ordinalPosition": 1 }
            },
            "materialized": false,
            "definition": "SELECT p.id FROM profiles p LEFT JOIN accounts a ON a.id = p.id"
        }
    });
    let catalog = SchemaCatalog::from_json(&parsed.to_string()).unwrap();

    for view in ["account_view", "profile_accounts"] {
        assert_eq!(
            no_mistakes_postgres_rules::bounded_statements::evaluate::visible_key(&catalog, view),
            None
        );
        assert!(
            no_mistakes_postgres_rules::bounded_statements::evaluate::has_reportable_shape(
                &catalog, view
            )
        );
    }

    let sql = "SELECT id FROM account_view;\nSELECT id FROM account_view WHERE id = $1;\nSELECT id FROM profile_accounts;\nSELECT id FROM profile_accounts WHERE id = $1;\nSELECT id FROM account_view LIMIT 1;";
    let facts = extract_sql_statement_facts(sql);
    let offending_lines: Vec<usize> = facts
        .bounds
        .iter()
        .filter(|fact| !offenders(fact, &catalog).is_empty())
        .map(|fact| fact.line)
        .collect();
    assert_eq!(offending_lines, vec![1, 2, 3, 4]);
}

#[test]
fn sibling_sql_extractors_preserve_only_for_inheritance_parent_proofs() {
    let only_lock = no_mistakes_postgres_sql::extract_locking_select_metadata(
        "SELECT id FROM ONLY accounts WHERE id = $1 FOR UPDATE",
    )
    .unwrap();
    assert!(only_lock[0].only_tables.contains("accounts"));

    let inherited_lock = no_mistakes_postgres_sql::extract_locking_select_metadata(
        "SELECT id FROM accounts WHERE id = $1 FOR UPDATE",
    )
    .unwrap();
    assert!(!inherited_lock[0].only_tables.contains("accounts"));

    let only_conflict = no_mistakes_postgres_sql::analyze_conflict_inserts(
        "INSERT INTO profiles (id) SELECT id FROM ONLY accounts WHERE id = $1 ON CONFLICT (id) DO NOTHING",
    )
    .unwrap();
    assert!(
        only_conflict[0]
            .source
            .pinned_source
            .as_ref()
            .unwrap()
            .relations[0]
            .only
    );

    let inherited_conflict = no_mistakes_postgres_sql::analyze_conflict_inserts(
        "INSERT INTO profiles (id) SELECT id FROM accounts WHERE id = $1 ON CONFLICT (id) DO NOTHING",
    )
    .unwrap();
    assert!(
        !inherited_conflict[0]
            .source
            .pinned_source
            .as_ref()
            .unwrap()
            .relations[0]
            .only
    );
}
