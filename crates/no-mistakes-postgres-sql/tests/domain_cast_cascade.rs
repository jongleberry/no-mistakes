use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn domain_cast_cascade_removes_only_bound_expressions() {
    let sql = include_str!(
        "../../../test-cases/rules/postgres-column-check-constraints/fixture/domain-cast-cascade/schema.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let items = state.relation("public", "items").unwrap();

    assert!(
        items.coverage.all_proven(),
        "{:#?}",
        state.opaque_statements
    );
    assert_eq!(
        items.check_constraints.keys().collect::<Vec<_>>(),
        ["retained_count_nonnegative"]
    );
    assert_eq!(items.indexes.keys().collect::<Vec<_>>(), ["items_id_idx"]);
    assert_eq!(items.columns[1].default_expression, None);
    assert_eq!(items.columns[2].default_expression.as_deref(), Some("0"));
}

#[test]
fn declaration_bindings_follow_alter_and_table_copies() {
    let sql = include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/domain_cast_cascade_copies.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    for table in ["items", "item_children", "item_copies", "item_plain"] {
        let items = state.relation("public", table).unwrap();
        assert!(items.coverage.all_proven(), "{table}: {:?}", items.coverage);
        assert!(items.check_constraints.is_empty(), "{table}");
        assert_eq!(items.columns[2].default_expression, None, "{table}");
        assert_eq!(items.columns[3].default_expression, None, "{table}");
        let replaced = matches!(table, "items" | "item_children").then_some("0");
        assert_eq!(
            items.columns[1].default_expression.as_deref(),
            replaced,
            "{table}"
        );
    }
    assert!(state
        .relation("public", "item_copies")
        .unwrap()
        .indexes
        .is_empty());
}
