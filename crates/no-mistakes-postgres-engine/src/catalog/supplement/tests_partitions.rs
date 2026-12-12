#[test]
fn catalog_supplies_partition_facts_and_ctas_index_state() {
    let result = projection_fixture();
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let events = sql.table("events").unwrap();
    assert_eq!(sql.has_descendants("events"), Some(true));
    assert_eq!(sql.has_descendants("detached_events"), Some(false));
    assert_eq!(events.omitted_partition_leaves, Some(1));
    assert_eq!(
        events.partition_key.as_ref().unwrap().default_only,
        Some(false)
    );
    assert!(sql.table("detached_events").unwrap().partition_of.is_none());
    assert_eq!(
        sql.table("future_events").unwrap().partition_of.as_deref(),
        Some("events")
    );
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.relation == "public.future_events" || conflict.relation == "public.copied_entries"
    }));
    let copied = sql.table("copied_entries").unwrap();
    assert_eq!(copied.columns[0].name, "id");
    assert!(copied.indexes[0].valid);
    assert!(result.has_database_index_state("copied_entries"));
    assert!(!result.has_complete_database_index_state());
    assert!(sql.table("database_only").is_some());
    assert!(sql.relation_row_security("database_only").is_none());
    assert!(!result.has_database_index_state("audit.entries"));
}

#[test]
fn static_index_information_has_no_observed_operational_state() {
    let (_, state) = fixture();
    let catalog = super::static_projection(&state, Some("public")).unwrap();
    let index = &catalog.table("accounts").unwrap().indexes[0];
    assert_eq!(index.name, "accounts_email_idx");
    assert!(!index.valid);
    assert!(!index.ready);
    assert!(!index.live);
}

#[test]
fn invalid_supplied_table_fails_before_conflict_treatment() {
    let (root, state) = fixture();
    let result = supplement_from_file(&state, None, &root, "projection-invalid.json", &FsSources);
    let error = result
        .err()
        .expect("invalid table kind should fail validation");
    assert!(error
        .to_string()
        .contains("table accounts has unsupported relation kind sequence"));
    let old =
        serde_json::from_str(&std::fs::read_to_string(root.join("old-catalog.json")).unwrap())
            .unwrap();
    assert!(supplement_from_value(&state, None, old).is_err());
}

fn semantic_comparison_fixture() -> super::CatalogSupplement {
    load_public_fixture("semantic-comparison.sql", "semantic-comparison.json")
}

#[test]
fn agrees_with_database_deparsing_but_reports_changed_defaults_and_actions() {
    let result = semantic_comparison_fixture();
    let conflicts = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        conflicts,
        [
            ("column:public.entries.cast_text", "defaultExpression"),
            ("column:public.entries.changed_tags", "defaultExpression"),
            ("constraint:public.entries.entries_drift_fk", "definition"),
        ]
        .into()
    );
}

#[test]
fn omitted_partition_leaves_preserve_unrelated_coverage_without_index_state() {
    let result = semantic_comparison_fixture();
    for category in SchemaCoverageCategory::ALL {
        assert!(result.has_complete_category(category), "{category:?}");
    }
    assert!(result.has_database_index_state("entries"));
    assert!(!result.has_database_index_state("events_default"));
    assert!(!result.has_complete_database_projection_index_state());
}

#[test]
fn index_null_distinctness_must_match_before_reusing_runtime_state() {
    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("index-null-distinctness-migration.sql");
    let snapshot = crate::catalog::from_state::snapshot_from_state(
        &load("index-null-distinctness-database.sql"),
        Some("public"),
    );
    let result = super::merge::merge(
        &migration,
        Some("public"),
        "index-null-distinctness-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(result.conflicts.len(), 1);
    assert!(!result.has_complete_database_index_state());
    assert!(result.has_complete_database_projection_index_state());
    assert_eq!(
        result.conflicts[0].object,
        "index:public.entries.entries_nullable_key_idx"
    );
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    let index_states = |catalog: &crate::SchemaCatalog| {
        catalog
            .table("entries")
            .unwrap()
            .indexes
            .iter()
            .map(|idx| (idx.name.clone(), idx.valid && idx.ready && idx.live))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let mut expected = index_states(&db);
    assert_eq!(expected.len(), 3);
    assert!(expected.values().all(|valid| *valid));
    expected.insert("entries_nullable_key_idx".to_owned(), false);
    assert_eq!(index_states(&sql), expected);
    for catalog in [&sql, &db] {
        let bounded = catalog.bounded_unique_indexes("entries");
        assert_eq!(bounded.len(), 1);
        assert_eq!(bounded[0].name, "entries_stable_key_idx");
        assert!(bounded[0].nulls_not_distinct);
    }
}

#[test]
fn public_observation_preserves_other_schemas_and_defaults_relation_kind() {
    let root = fixture_root();
    let name = "review-scope.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = super::supplement_from_value(
        &state,
        None,
        serde_json::from_reader(std::fs::File::open(root.join("review-scope.json")).unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.relation("public.entries").is_some());
    assert!(catalog.table("audit.entries").is_some());
    assert!(!result.has_database_index_state("audit.entries"));
}

#[test]
fn partition_foreign_keys_follow_the_selected_parent() {
    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("leaf-keys-migration.sql");
    let database = load("leaf-keys-database.sql");
    let snapshot = crate::catalog::from_state::snapshot_from_state(&database, Some("public"));
    let result = super::merge::merge(
        &migration,
        Some("public"),
        "leaf-keys-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert!(result
        .conflicts
        .iter()
        .any(|conflict| conflict.object == "constraint:public.rolls.cloth_dye_fk"));
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    assert_eq!(sql.table("strips").unwrap().foreign_keys.len(), 2);
    for leaf in ["strips", "rolls"] {
        let keys = &db.table(leaf).unwrap().foreign_keys;
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].columns, ["trim_id"]);
    }
}
