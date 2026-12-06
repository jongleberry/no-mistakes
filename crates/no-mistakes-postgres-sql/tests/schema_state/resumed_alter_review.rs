use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn conflicting_local_check_withholds_only_the_childs_constraint_evidence() {
    let state = replay(&["11_conflicting_inherited_check.sql"]);
    let child = state.relation("public", "conflicting_check_child").unwrap();
    assert!(!child.coverage.constraints.is_proven());
    assert_eq!(
        child.check_constraints["positive"].definition,
        "CHECK (id > 0)"
    );
    assert!(!child.check_constraints["positive"].local);
    let control = state
        .relation("public", "conflicting_check_control")
        .unwrap();
    assert!(control.coverage.constraints.is_proven());
    assert_eq!(
        control.check_constraints["positive"].definition,
        "CHECK (id > 0)"
    );
}

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-5414-resumed-alter"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn plain_drop_removes_only_constraint_triggers_owned_by_the_reference() {
    const SETUP: &str = "01_drop_constraint_trigger.sql";
    let initial = replay(&[SETUP]);
    let table = initial.relation("public", "trigger_owner").unwrap();
    assert!(table.triggers.contains_key("automatic"));
    let final_state = replay(&[SETUP, "02_plain_drop.sql"]);
    let table = final_state.relation("public", "trigger_owner").unwrap();
    assert!(table.coverage.all_proven());
    assert_eq!(
        table
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["independent"]
    );
}

#[test]
fn attachment_distinguishes_match_full_from_simple_and_normalizes_the_default() {
    const SETUP: &str = "03_fk_match.sql";
    let attached = replay(&[SETUP]);
    let child = attached.relation("public", "match_child").unwrap();
    assert!(child.coverage.constraints.is_proven());
    assert_eq!(child.foreign_keys.len(), 2);
    assert!(child.foreign_keys["parent_full"].partition_of.is_some());
    assert!(child.foreign_keys["own_simple"].partition_of.is_none());

    let simple = attached.relation("public", "simple_child").unwrap();
    assert!(simple.coverage.constraints.is_proven());
    assert_eq!(simple.foreign_keys.len(), 1);
    assert!(simple.foreign_keys["comparable_local"]
        .partition_of
        .is_some());

    let removed = replay(&[SETUP, "04_drop_parent_match.sql"]);
    let child = removed.relation("public", "match_child").unwrap();
    assert!(child.coverage.constraints.is_proven());
    assert_eq!(
        child
            .foreign_keys
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["own_simple"]
    );
}

#[test]
fn a_foreign_key_can_be_added_and_validated_in_one_alter() {
    let state = replay(&["05_validate_same_statement.sql"]);
    for (table, constraint) in [
        ("fk_owner", "fk_checked"),
        ("reverse_fk_owner", "reverse_fk_checked"),
    ] {
        let owner = state.relation("public", table).unwrap();
        assert!(owner.coverage.constraints.is_proven(), "{table}");
        assert!(owner.foreign_keys[constraint].validated, "{table}");
    }
}

#[test]
fn dropping_an_uncovered_partition_preserves_the_parent_index_uncertainty() {
    let state = replay(&["06_drop_uncovered_partition.sql"]);
    assert!(state.relation("public", "uncovered_leaf").is_none());
    let pending = state.relation("public", "indexed_root").unwrap();
    assert!(pending.coverage.partitions.is_proven());
    assert!(!pending.coverage.indexes.is_proven());
    assert!(pending.indexes.contains_key("still_pending"));
    let valid = state.relation("public", "valid_root").unwrap();
    assert!(valid.coverage.all_proven());
    assert!(valid.indexes.contains_key("still_valid"));
}

#[test]
fn conditional_default_changes_respect_recursive_alter_scope() {
    let state = replay(&["07_conditional_defaults.sql"]);
    for name in [
        "recursive_default",
        "recursive_default_child",
        "only_default",
    ] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{name}");
        assert!(relation.coverage.constraints.is_proven(), "{name}");
        assert!(relation.coverage.indexes.is_proven(), "{name}");
    }
    let child = state.relation("public", "only_default_child").unwrap();
    assert!(child.coverage.all_proven());
    assert_eq!(child.columns[0].default_expression.as_deref(), Some("2"));
}
