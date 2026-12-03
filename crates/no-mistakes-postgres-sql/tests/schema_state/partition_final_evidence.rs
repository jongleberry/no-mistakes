use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::CategoryCoverage;

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-partition-final-evidence"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn detach_preserves_independent_child_facts_with_or_without_observed_membership() {
    const SETUP: &str = "01_detach_setup.sql";
    const ATTACH: &str = "02_detach_external_membership.sql";
    const DETACH: &str = "03_detach.sql";
    for state in [replay(&[SETUP, DETACH]), replay(&[SETUP, ATTACH, DETACH])] {
        let child = state
            .relation("public", "external_membership_child")
            .unwrap();
        assert!(child.coverage.all_proven());
        assert_eq!(child.partition_of, None);
        assert!(child.columns[0].local);
        assert_eq!(child.columns[0].inheritance_count, 0);
        assert!(!child.columns[0].nullable);
        assert_eq!(child.indexes.len(), 1);
        assert_eq!(child.indexes["independent_idx"].partition_of, None);
    }
}

#[test]
fn optional_attachment_with_no_visible_targets_does_not_poison_other_tables() {
    let state = replay(&["04_unobserved_optional_attachment.sql"]);
    assert!(state.opaque_statements.is_empty());
    assert!(state.relation("public", "unseen_root").is_none());
    assert!(state.relation("public", "unseen_child").is_none());
    let independent = state.relation("public", "independent").unwrap();
    assert!(independent.coverage.all_proven());
    assert!(independent.indexes.contains_key("independent_pkey"));
}

#[test]
fn detaching_a_complete_index_tree_leaves_an_unrelated_pending_tree_separate() {
    let state = replay(&["05_unrelated_pending_index.sql"]);
    let unrelated = state.relation("public", "unrelated_root").unwrap();
    assert!(matches!(
        unrelated.coverage.indexes,
        CategoryCoverage::Unknown { line: 3, .. }
    ));
    assert!(unrelated.coverage.partitions.is_proven());

    let complete = state.relation("public", "complete_root").unwrap();
    assert!(complete.coverage.all_proven());
    assert!(complete.indexes.contains_key("complete_index"));
    let detached = state.relation("public", "complete_leaf").unwrap();
    assert!(detached.coverage.all_proven());
    assert_eq!(detached.partition_of, None);
    assert_eq!(detached.indexes["complete_leaf_id_idx"].partition_of, None);
}

#[test]
fn dropping_a_referencing_column_removes_only_its_local_foreign_key() {
    let state = replay(&["06_drop_local_fk.sql"]);
    let relation = state.relation("public", "referenced_columns").unwrap();
    assert!(relation.coverage.all_proven());
    assert_eq!(relation.columns.len(), 1);
    assert_eq!(relation.columns[0].name, "retained_id");
    assert_eq!(relation.foreign_keys.len(), 1);
    assert_eq!(
        relation.foreign_keys["retained_fk"].columns,
        ["retained_id"]
    );
    let target = state.relation("public", "key_owner").unwrap();
    assert!(target.coverage.all_proven());
    assert!(target.primary_key.is_some());
}

#[test]
fn altering_a_known_check_does_not_invent_an_unproven_inherited_copy() {
    let state = replay(&["07_partial_check_rename_and_validate.sql"]);
    let root = state.relation("public", "check_source").unwrap();
    assert!(root.check_constraints["renamed"].validated);
    assert!(!root.check_constraints.contains_key("positive"));
    let child = state.relation("public", "check_descendant").unwrap();
    assert!(!child.coverage.constraints.is_proven());
    assert!(child.coverage.columns.is_proven());
    assert!(child.coverage.partitions.is_proven());
    assert_eq!(child.check_constraints.len(), 1);
    assert!(child.check_constraints["own_check"].local);
}

#[test]
fn dropping_a_known_check_with_an_unproven_inherited_copy_retains_the_local_check() {
    let state = replay(&[
        "07_partial_check_rename_and_validate.sql",
        "08_drop_partial_inherited_check.sql",
    ]);
    let root = state.relation("public", "check_source").unwrap();
    assert!(root.check_constraints.is_empty());
    let child = state.relation("public", "check_descendant").unwrap();
    assert!(!child.coverage.constraints.is_proven());
    assert!(child.coverage.columns.is_proven());
    assert_eq!(child.check_constraints.len(), 1);
    assert!(child.check_constraints["own_check"].local);
}

#[test]
fn renaming_a_not_null_constraint_preserves_nullability_until_it_is_dropped() {
    const RENAME: &str = "09_rename_named_not_null.sql";
    let state = replay(&[RENAME]);
    let relation = state.relation("public", "required_columns").unwrap();
    assert!(relation.coverage.all_proven());
    assert!(!relation.columns[0].nullable);

    let state = replay(&[RENAME, "10_drop_renamed_not_null.sql"]);
    let relation = state.relation("public", "required_columns").unwrap();
    assert!(!relation.coverage.columns.is_proven() || relation.columns[0].nullable);
    assert!(relation.coverage.constraints.is_proven());
}
