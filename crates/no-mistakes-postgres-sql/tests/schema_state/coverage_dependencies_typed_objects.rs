#[test]
fn domain_cascade_removes_dependent_views_and_allows_recreation() {
    let state = replay("domain_cascade_views_and_routines.sql");
    assert!(state.relation("public", "quantity_report").is_none());
    let recreated = state.relation("public", "quantities").unwrap();
    let view = recreated.view.as_ref().unwrap();
    assert!(view.has_proven_definition());
    assert!(view.definition.contains("SELECT 2"));
    for name in ["quantities", "shadowed_quantities"] {
        let surviving = state.relation("audit", name).unwrap();
        assert!(
            surviving.view.as_ref().unwrap().has_proven_definition(),
            "{name}"
        );
    }
}

#[test]
fn domain_cascade_removes_routines_with_bound_domain_dependencies() {
    let state = replay("domain_cascade_views_and_routines.sql");
    let routines: Vec<_> = state
        .functions
        .keys()
        .map(|key| (key.schema.as_str(), key.name.as_str()))
        .collect();
    assert_eq!(
        routines,
        [
            ("audit", "get_quantity"),
            ("audit", "read_quantity"),
            ("public", "catalog_label")
        ]
    );
    assert!(state
        .functions
        .values()
        .all(|routine| routine.has_proven_definition()));
}

#[test]
fn domain_cascade_keeps_unqualified_generated_casts_uncertain_on_dynamic_path() {
    let state = replay("domain_cast_dynamic_search_path.sql");
    let relation = state.relation("public", "line_items").unwrap();
    assert!(!relation.coverage.columns.is_proven());
    let columns: Vec<_> = relation
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(columns, ["amount", "inferred", "added"]);
}

#[test]
fn domain_shadow_preserves_qualified_builtin_casts_and_routine_signatures() {
    let files = load_sql_files(
        &fixture_dir("edge-cases"),
        &[
            "domain_shadowed_builtin.sql",
            "domain_shadowed_builtin_drop.sql",
        ],
    );
    let base = &files[0].1;
    let before = SchemaState::from_named_files(&[("01.sql", base)]);
    let signatures: Vec<_> = before
        .functions
        .keys()
        .map(|key| (key.name.as_str(), key.argument_types[0].as_str()))
        .collect();
    assert_eq!(
        signatures,
        [("builtin_label", "text"), ("label", "public.text")]
    );
    let after = SchemaState::from_named_files(&[("01.sql", base), ("02.sql", &files[1].1)]);
    let labels = after.relation("public", "labels").unwrap();
    assert!(labels.coverage.columns.is_proven());
    assert_eq!(
        labels
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["raw", "builtin_label"],
    );
    assert_eq!(after.functions.len(), 1);
    assert_eq!(after.functions.keys().next().unwrap().name, "builtin_label");
}
