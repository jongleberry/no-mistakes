pub(super) fn live_cols(
    s: &[&no_mistakes_postgres_engine::SqlSchemaFileFacts],
) -> super::LiveColumns {
    super::replay_schema(s, &mut Default::default(), Default::default()).0
}

#[test]
fn guarded_creates_use_the_creation_namespace_with_temporary_shadows() {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/fixture/creation-namespace/sql/schema.sql"
    ));
    let file = no_mistakes_postgres_sql::extract_migration_facts(text);
    let live = live_cols(&[&file]);
    assert_eq!(live.len(), 5);
    for table in ["items", "public.qualified_items"] {
        assert!(live[table]["id"].is_primary_key);
        assert!(live[table]["derived"].is_generated);
        assert!(!live[table].contains_key("replacement"));
    }
    assert_eq!(live["audit.scoped_items"].len(), 1);
    assert!(live["public.scoped_items"]["derived"].is_generated);
    assert!(!live["public.scoped_items"].contains_key("replacement"));
    let index = super::column_index(&live);
    assert_eq!(index.resolve("scoped_items"), "scoped_items");
    assert_eq!(index.resolve("singleton"), "public.singleton");
}

#[test]
fn manually_constructed_schema_facts_keep_legacy_table_compatibility() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-generated-column-predicates/fixture/review-followups",
    );
    let text = std::fs::read_to_string(root.join("sql/schema.sql")).unwrap();
    let mut file = no_mistakes_postgres_sql::extract_migration_facts(&text);
    file.table_events.clear();
    file.table_events_collected = false;
    let live = live_cols(&[&file]);
    assert!(live.contains_key("orders"));
}

#[test]
fn replay_handles_legacy_quoted_names_and_unresolved_ddl_owners() {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/replay-ownership.sql"
    ));
    let mut facts = no_mistakes_postgres_sql::extract_migration_facts(text);
    let live = live_cols(&[&facts]);
    assert!(live["items"]["g"].is_generated);
    assert!(!live.contains_key("public.items"));
    for table in ["first_schema.shared", "second_schema.shared"] {
        assert!(!live[table].contains_key("g"));
    }
    facts.table_events.clear();
    facts.table_events_collected = false;
    let legacy = live_cols(&[&facts]);
    assert!(legacy["legacy spaced name"]["g"].is_generated);
}

#[test]
fn conditional_alter_does_not_add_columns_to_absent_tables() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/conditional-alter",
    );
    let text = std::fs::read_to_string(root.join("schema.sql")).unwrap();
    let file = no_mistakes_postgres_sql::extract_migration_facts(&text);
    let live = live_cols(&[&file]);
    assert!(!live.contains_key("absent"));
    assert!(live["orders"]["computed"].is_generated);
    assert!(!live["orders"]["updated_at"].is_generated);
}

#[test]
fn drop_column_removes_dropped_generated_columns_from_live_catalog() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/catalog-generated-identity",
    );
    let text = std::fs::read_to_string(root.join("migration.sql")).unwrap();
    let file = no_mistakes_postgres_sql::extract_migration_facts(&text);
    let live = live_cols(&[&file]);
    assert!(!live["dropped_items"].contains_key("derived"));
    assert!(live["dropped_items"].contains_key("value"));
}

#[test]
fn dropping_composite_primary_key_member_clears_surviving_primary_key_flags() {
    let sql = predicate_sql!("composite-key.sql");
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["composite"]["a"].is_primary_key);
    assert!(live["composite"]["b"].is_primary_key);
    assert!(!live["broken_pk"]["b"].is_primary_key);
    assert!(!live["cascaded"].contains_key("g"));
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    assert!(super::tracked_columns(&live, &opts).is_empty());
}

#[test]
fn drop_column_resolves_qualified_and_unqualified_tables_while_guarding_ambiguity() {
    let sql = predicate_sql!("drop-ambiguity.sql");
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(!live["public.items"].contains_key("derived"));
    assert!(!live["public.plain_items"].contains_key("derived"));
    assert!(live["public.shared"].contains_key("derived"));
    assert!(live["temp_shadowed"].contains_key("derived"));
    assert!(live["recreated"]["derived"].is_generated);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    let tracked: Vec<_> = super::tracked_columns(&live, &opts)
        .into_iter()
        .map(|item| (item.table, item.column))
        .collect();
    assert_eq!(
        tracked,
        vec![
            ("public.shared".to_string(), "derived".to_string()),
            ("recreated".to_string(), "derived".to_string()),
            ("temp_shadowed".to_string(), "derived".to_string()),
        ]
    );
}

#[test]
fn cascade_drop_clears_primary_key_when_cascaded_column_is_in_pk() {
    let sql = predicate_sql!("cascade-key.sql");
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(!live["broken"].contains_key("g"));
    assert!(!live["broken"]["b"].is_primary_key);
    assert!(!live["chained"].contains_key("k"));
    assert!(!live["chained"]["b"].is_primary_key);
    assert!(!live["preserved"].contains_key("g"));
    assert!(live["preserved"]["b"].is_primary_key);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    let tracked: Vec<_> = super::tracked_columns(&live, &opts)
        .into_iter()
        .map(|item| (item.table, item.column))
        .collect();
    assert_eq!(tracked, vec![("preserved".to_string(), "h".to_string())]);
}

#[test]
fn replay_preserves_creation_namespace_cascade_and_bound_qualification() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/review-live-regressions.sql"
    ));
    let facts = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&facts]);
    assert!(live["items"]["g"].is_generated);
    assert!(!live["items"].contains_key("replacement"));
    assert_eq!(live["cascading"]["g"].generated_function_arg_columns, ["b"]);
    assert!(live["reverse_case"]["g"].is_generated);
    assert!(live["audit.reverse_case"]["other"].is_generated);
    assert!(live["public.qualified"]["g"].is_generated);
    assert!(live["public.qualified"].contains_key("another"));
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        require_argument_is_primary_key: Some(true),
        ..Default::default()
    })
    .unwrap();
    let tracked: Vec<_> = super::tracked_columns(&live, &opts)
        .into_iter()
        .map(|item| (item.table, item.column))
        .collect();
    assert_eq!(
        tracked,
        vec![
            ("audit.reverse_case".to_string(), "other".to_string()),
            ("cascading".to_string(), "g".to_string()),
            ("items".to_string(), "g".to_string()),
            ("qualified".to_string(), "g".to_string()),
            ("reverse_case".to_string(), "g".to_string()),
        ]
    );
}
