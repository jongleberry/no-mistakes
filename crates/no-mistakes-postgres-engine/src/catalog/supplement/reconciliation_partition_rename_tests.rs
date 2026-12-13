use super::{supplement_from_file, tests::fixture_root};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn views_reconcile_on_both_paths_of_a_conditional_partition_rename_and_cascade() {
    let root = fixture_root().join("foreign-partition");
    let name = "rename-view-cascade.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    assert!(!state
        .relation("public", "archive_report")
        .unwrap()
        .view
        .as_ref()
        .unwrap()
        .has_proven_presence());
    for catalog in [
        "rename-view-cascade-committed.json",
        "rename-view-cascade-rolled-back.json",
    ] {
        let supplement =
            supplement_from_file(&state, Some("public"), &root, catalog, &FsSources).unwrap();
        assert!(
            supplement.conflicts.is_empty(),
            "{catalog}: {:?}",
            supplement.conflicts
        );
    }
}

#[test]
fn views_and_row_type_dependents_reconcile_on_both_paths_of_caught_detach_and_cascade() {
    let root = fixture_root().join("foreign-partition");
    let name = "detach-view-cascade.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    for view_name in ["archive_report", "domain_report"] {
        assert!(
            !state
                .relation("public", view_name)
                .unwrap()
                .view
                .as_ref()
                .unwrap()
                .has_proven_presence(),
            "{view_name} should be possibly removed"
        );
    }
    let archive_row = ("public".into(), "archive_row".into());
    assert_eq!(state.domains.get(&archive_row), Some(&false));
    let read_archive = state
        .functions
        .values()
        .find(|function| function.definition.contains("read_archive"))
        .expect("read_archive should remain as an uncertain function");
    assert!(!read_archive.has_proven_identity());
    assert!(!read_archive.has_proven_definition());
    assert!(
        state
            .opaque_statements
            .iter()
            .all(|gap| !gap.reason.contains("same-name replacement")),
        "{:?}",
        state.opaque_statements
    );
    for catalog in [
        "detach-view-cascade-detached.json",
        "detach-view-cascade-rolled-back.json",
    ] {
        let supplement =
            supplement_from_file(&state, Some("public"), &root, catalog, &FsSources).unwrap();
        assert!(
            supplement.conflicts.is_empty(),
            "{catalog}: {:?}",
            supplement.conflicts
        );
    }
}

#[test]
fn foreign_schema_move_guards_keep_local_tables_and_withhold_uncertain_foreign_facts() {
    let root = fixture_root().join("foreign-partition");
    let name = "foreign-schema-move-guards.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);

    let local = state.relation("public", "local_rows").unwrap();
    assert!(local.coverage.all_proven());
    assert!(state.relation("archive_history", "local_rows").is_none());

    let remote = state.relation("public", "remote_rows").unwrap();
    assert!(!remote.coverage.partitions.is_proven());
    assert!(state.relation("archive_history", "remote_rows").is_none());
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(
        state.opaque_statements[0].target,
        Some(("public".into(), "remote_rows".into()))
    );
}

#[test]
fn cyclic_possible_cascade_through_column_domain_terminates_and_marks_dependents_uncertain() {
    let root = fixture_root().join("foreign-partition");
    let name = "detach-cyclic-cascade.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);

    for view_name in ["archive_report", "report"] {
        assert!(
            !state
                .relation("public", view_name)
                .unwrap()
                .view
                .as_ref()
                .unwrap()
                .has_proven_presence(),
            "{view_name} should be possibly removed"
        );
    }
    assert_eq!(
        state
            .domains
            .get(&("public".into(), "archive_view_row".into())),
        Some(&false)
    );
    let func = state
        .functions
        .values()
        .find(|function| function.definition.contains("public.f"))
        .expect("public.f should remain uncertain");
    assert!(!func.has_proven_identity());
}

#[test]
fn definite_parent_cascade_drops_shared_routine_before_possible_child_invalidation() {
    let root = fixture_root().join("foreign-partition");
    let name = "detach-shared-routine-recreate.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);

    let total = state
        .functions
        .values()
        .find(|function| function.definition.contains("total"))
        .expect("recreated public.total should be present");
    assert!(total.has_proven_identity());
    assert!(total.has_proven_definition());
    assert!(total.definition.contains("42"), "{}", total.definition);
}
