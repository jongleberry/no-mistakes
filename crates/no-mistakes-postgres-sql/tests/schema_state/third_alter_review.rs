use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-review-third"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn same_statement_drop_precedes_adding_a_replacement_constraint() {
    let state = replay(&["1_execution_order.sql"]);
    let table = state.relation("public", "reordered").unwrap();
    assert!(table.coverage.all_proven());
    assert_eq!(table.unique_constraints["replace_key"].columns, ["new_col"]);
    assert_eq!(
        table.indexes["replace_key"].keys[0].column.as_deref(),
        Some("new_col")
    );
}

#[test]
fn attach_and_detach_update_identity_through_partition_subtrees() {
    let original = "2_detached_identity.sql";
    for (state, detached) in [
        (replay(&[original]), false),
        (replay(&[original, "3_detach_and_attach.sql"]), true),
    ] {
        for (table, identity) in [
            ("identity_root", true),
            ("identity_middle", !detached),
            ("identity_leaf", !detached),
            ("identity_external", detached),
            ("identity_external_leaf", false),
        ] {
            let relation = state.relation("public", table).unwrap();
            assert!(relation.coverage.columns.is_proven(), "{table}");
            assert_eq!(relation.columns[0].identity.is_some(), identity, "{table}");
            assert!(!relation.columns[0].nullable, "{table}");
        }
    }
}

#[test]
fn recursive_additions_propagate_not_null_without_inheriting_primary_keys() {
    let state = replay(&["4_inherited_not_null.sql"]);
    for (table, column, inheritance_count) in [
        ("values_root", "payload", 0),
        ("values_child", "payload", 1),
        ("values_grandchild", "payload", 1),
        ("pk_child", "id", 1),
        ("index_pk_child", "id", 1),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.columns.is_proven(), "{table}");
        assert!(relation.primary_key.is_none(), "{table}");
        let column = relation
            .columns
            .iter()
            .find(|candidate| candidate.name == column)
            .unwrap();
        assert!(!column.nullable, "{table}");
        assert_eq!(column.inheritance_count, inheritance_count, "{table}");
    }
}

#[test]
fn copied_foreign_keys_skip_taken_names_and_clip_the_suffix() {
    let state = replay(&["5_fk_constraint_names.sql"]);
    let relation = state.relation("public", "fk_child").unwrap();
    assert!(relation.coverage.constraints.is_proven());
    assert_eq!(
        relation
            .foreign_keys
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghi_1",
            "fk_2",
        ]
    );
}
