use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-late-index-evidence"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn drops_nullability_before_constraint_promotion_and_preserves_not_null_ownership() {
    let state = replay(&["01_constraint_order.sql"]);
    for (table, nullable) in [
        ("promotion_first", false),
        ("drop_first", false),
        ("explicit_pk", true),
        ("promoted_pk", false),
        ("synthesized_pk", false),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.all_proven(), "{table}");
        assert_eq!(relation.columns[0].nullable, nullable, "{table}");
    }
}

#[test]
fn merged_partition_checks_become_inherited_and_owner_qualifiers_are_normalized() {
    const SETUP: &str = "02_check_merge.sql";
    let before = replay(&[SETUP]);
    for (table, local) in [("partition_child", false), ("ordinary_child", true)] {
        let relation = before.relation("public", table).unwrap();
        assert!(relation.coverage.constraints.is_proven(), "{table}");
        let check = &relation.check_constraints["legal"];
        assert_eq!(check.local, local, "{table}");
        assert_eq!(check.inheritance_count, 1, "{table}");
    }
    let merged = before.relation("public", "qualified_merged").unwrap();
    assert!(merged.coverage.constraints.is_proven());
    let check = &merged.check_constraints["positive"];
    assert_eq!(check.inheritance_count, 2);
    assert_eq!(check.definition, "CHECK (id > 0)");

    let after = replay(&[SETUP, "03_drop_checks.sql"]);
    for (table, survives) in [("partition_child", false), ("ordinary_child", true)] {
        let relation = after.relation("public", table).unwrap();
        assert!(relation.coverage.constraints.is_proven(), "{table}");
        assert_eq!(
            relation.check_constraints.contains_key("legal"),
            survives,
            "{table}"
        );
    }
}

#[test]
fn detaching_the_last_partition_does_not_revalidate_a_pending_index() {
    let state = replay(&["04_index_validity.sql"]);
    let pending = state.relation("public", "invalid_owner").unwrap();
    assert!(!pending.coverage.indexes.is_proven());
    assert!(pending.coverage.constraints.is_proven());
    assert!(pending.coverage.partitions.is_proven());
    assert!(pending.indexes.contains_key("pending_key"));

    let valid = state.relation("public", "valid_owner").unwrap();
    assert!(valid.coverage.all_proven());
    assert!(valid.indexes.contains_key("complete_key"));
    for table in ["invalid_child", "valid_child"] {
        let child = state.relation("public", table).unwrap();
        assert!(child.coverage.all_proven());
        assert_eq!(child.partition_of, None);
    }
}

#[test]
fn expression_and_predicate_indexes_with_unknown_routine_bindings_are_not_reused() {
    let state = replay(&["05_routine_bindings.sql"]);
    for (table, candidate) in [
        ("expression_child", "existing_expression"),
        ("predicate_child", "existing_predicate"),
    ] {
        let child = state.relation("public", table).unwrap();
        assert!(!child.coverage.indexes.is_proven(), "{table}");
        assert!(child.coverage.columns.is_proven(), "{table}");
        assert_eq!(child.indexes[candidate].partition_of, None, "{table}");
    }
}

#[test]
fn subscripted_index_expressions_keep_the_base_or_last_field_name() {
    let state = replay(&["06_subscript_names.sql"]);
    let child = state.relation("public", "arrays_leaf").unwrap();
    assert!(child.coverage.indexes.is_proven());
    for (index, parent) in [
        ("arrays_leaf_items_idx", "first_item"),
        ("arrays_leaf_span_idx", "first_span"),
    ] {
        assert_eq!(
            child.indexes[index].partition_of,
            Some(("public".into(), "arrays".into(), parent.into()))
        );
    }
}
