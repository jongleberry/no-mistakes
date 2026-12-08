use super::load_state;
use no_mistakes_postgres_engine::SchemaCatalog;

#[test]
fn inheritance_parent_unique_keys_require_only_scans_while_partitioned_tables_keep_keys() {
    let state = load_state("edge-cases", &["inheritance_parent_keys.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let id = vec!["id".to_string()];

    assert!(catalog.has_inheritance_descendants("accounts"));
    assert!(catalog.unique_keys("accounts").is_empty());
    assert!(catalog.bounded_unique_indexes("accounts").is_empty());
    assert!(!catalog.columns_pin_one_row("accounts", &id));

    let mut only_keys = catalog.unique_keys_for_scan("accounts", true);
    only_keys.sort();
    assert_eq!(only_keys, vec![vec!["email"], vec!["id"]]);
    assert_eq!(
        catalog
            .bounded_unique_indexes_for_scan("accounts", true)
            .len(),
        1
    );
    assert!(catalog.columns_pin_one_row_for_scan("accounts", &id, true));

    assert!(!catalog.has_inheritance_descendants("events"));
    assert_eq!(catalog.unique_keys("events"), vec![vec!["id"]]);
    assert!(catalog.columns_pin_one_row("events", &id));

    assert!(!catalog.has_inheritance_descendants("profiles"));
    assert_eq!(catalog.unique_keys("profiles"), vec![vec!["id"]]);
    assert!(catalog.columns_pin_one_row("profiles", &id));

    assert!(!catalog.has_inheritance_descendants("legacy_accounts"));
}
