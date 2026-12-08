use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::CategoryCoverage;

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-inherited-partial-evidence"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn identical_stored_expressions_merge_across_parents() {
    let state = replay(&["01_stored_expressions.sql"]);
    let merged = state.relation("public", "identical_expr").unwrap();
    assert!(merged.coverage.all_proven());
    for (column, default, generated) in
        [("amount", Some("5"), None), ("calc", None, Some("id + 1"))]
    {
        let column = merged
            .columns
            .iter()
            .find(|candidate| candidate.name == column)
            .unwrap();
        assert_eq!(column.inheritance_count, 2);
        assert!(!column.local);
        assert_eq!(column.default_expression.as_deref(), default);
        assert_eq!(column.generated_expression.as_deref(), generated);
    }
}

#[test]
fn inherited_column_conflicts_withhold_only_columns() {
    let state = replay(&["01_stored_expressions.sql"]);
    let compatible = state.relation("public", "compatible_spelling").unwrap();
    assert!(compatible.coverage.all_proven());
    assert_eq!(compatible.columns[0].data_type, "integer");
    for (table, line) in [("overridden_expr", 17), ("custom_spelling", 22)] {
        let relation = state.relation("public", table).unwrap();
        assert!(
            matches!(
                relation.coverage.columns,
                CategoryCoverage::Unknown { line: at, .. } if at == line
            ),
            "{table}"
        );
        assert!(relation.coverage.constraints.is_proven(), "{table}");
        assert!(relation.coverage.partitions.is_proven(), "{table}");
    }
    let overridden = state.relation("public", "overridden_expr").unwrap();
    let calc = overridden
        .columns
        .iter()
        .find(|column| column.name == "calc")
        .unwrap();
    assert_eq!(calc.generated_expression.as_deref(), Some("id + 3"));
    assert!(calc.local);
}

#[test]
fn newly_created_children_validate_inherited_checks_independently() {
    let state = replay(&["02_validated_check.sql"]);
    for table in ["check_parent", "other_parent", "check_partitioned"] {
        let parent = state.relation("public", table).unwrap();
        assert!(parent.coverage.constraints.is_proven());
        assert!(
            !parent.check_constraints["amount_valid"].validated,
            "{table}"
        );
    }

    for (table, count, local) in [
        ("validated_child", 1, false),
        ("validated_local", 2, true),
        ("validated_partition", 1, false),
    ] {
        let child = state.relation("public", table).unwrap();
        assert!(child.coverage.all_proven(), "{table}");
        let check = &child.check_constraints["amount_valid"];
        assert!(check.validated, "{table}");
        assert_eq!(check.inheritance_count, count, "{table}");
        assert_eq!(check.local, local, "{table}");
    }
}

#[test]
fn unproven_parent_constraints_do_not_hide_inherited_columns() {
    let state = replay(&["03_partial_inheritance.sql"]);
    let child = state.relation("public", "visible_child").unwrap();
    assert!(child.coverage.columns.is_proven());
    assert!(child.coverage.partitions.is_proven());
    assert!(!child.coverage.constraints.is_proven());
    assert_eq!(child.columns[0].name, "id");
    assert_eq!(child.columns[0].inheritance_count, 1);
    assert!(child.check_constraints.is_empty());
}

#[test]
fn changing_inherited_nullability_does_not_invent_unobserved_columns() {
    let state = replay(&["03_partial_inheritance.sql"]);
    let parent = state.relation("public", "column_parent").unwrap();
    assert!(parent.columns[0].nullable);
    assert!(!parent.coverage.columns.is_proven());

    let child = state.relation("public", "column_child").unwrap();
    assert!(child.columns.is_empty());
    assert!(matches!(
        child.coverage.columns,
        CategoryCoverage::Unknown { line: 7, .. }
    ));
    assert!(child.coverage.partitions.is_proven());
    assert!(child.coverage.indexes.is_proven());
    assert!(state
        .relation("public", "separate")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn a_shared_partition_index_stays_incomplete_until_both_branches_attach() {
    const SETUP: &str = "04_shared_pending_indexes.sql";
    const FIRST: &str = "05_complete_first_branch.sql";
    const LAST: &str = "06_complete_last_branch.sql";
    for (state, one, two) in [
        (replay(&[SETUP]), false, false),
        (replay(&[SETUP, FIRST]), true, false),
        (replay(&[SETUP, FIRST, LAST]), true, true),
    ] {
        for (table, proven) in [
            ("shared_root", one && two),
            ("branch_one", one),
            ("branch_two", two),
        ] {
            let relation = state.relation("public", table).unwrap();
            assert_eq!(relation.coverage.indexes.is_proven(), proven, "{table}");
            assert!(relation.coverage.partitions.is_proven(), "{table}");
        }

        for (table, index, parent, indexed_parent, attached) in [
            ("leaf_one", "leaf_one_idx", "branch_one", "pending_one", one),
            ("leaf_two", "leaf_two_idx", "branch_two", "pending_two", two),
        ] {
            let leaf = state.relation("public", table).unwrap();
            assert!(leaf.coverage.all_proven(), "{table}");
            assert_eq!(
                leaf.indexes[index].partition_of,
                attached.then(|| ("public".into(), parent.into(), indexed_parent.into()))
            );
        }
    }
}
