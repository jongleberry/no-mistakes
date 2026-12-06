use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn qualifications_preserve_table_arm_and_drop_each_dependent_view_once() {
    let files = load_sql_files(
        &fixture_dir("edge-cases"),
        &[
            "review_view_diamond_and_table_binding.sql",
            "review_view_diamond_drop.sql",
        ],
    );
    let before = SchemaState::from_named_files(&[(&files[0].0, &files[0].1)]);
    let view = before
        .relation("public", "qualified_table_with_subquery")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(view.has_proven_definition());
    assert!(
        view.definition.contains("FROM public.table_sort_anchor"),
        "{}",
        view.definition
    );
    let after =
        SchemaState::from_named_files(&[(&files[0].0, &files[0].1), (&files[1].0, &files[1].1)]);
    for name in [
        "closure_left",
        "closure_right",
        "closure_shared",
        "qualified_table_with_subquery",
    ] {
        assert!(after.relation("public", name).is_none(), "{name}");
    }
    assert!(after.relation("public", "table_sort_anchor").is_some());
}

#[test]
fn generated_array_names_from_other_schemas_stay_proven_after_a_type_drop() {
    let file = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_array_catalog_scope.sql"],
    );
    let state = SchemaState::from_named_files(&[(&file[0].0, &file[0].1)]);
    for name in ["qualified_array_other_scope", "catalog_array_other_scope"] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.coverage.all_proven(), "{name}");
        assert!(relation.primary_key.is_some(), "{name}");
    }
    assert!(state.enums[&("other_array_scope".into(), "scope_state".into())].has_proven_values());
}
