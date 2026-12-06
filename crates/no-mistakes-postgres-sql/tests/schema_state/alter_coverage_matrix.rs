use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{CategoryCoverage, SchemaCoverageCategory as Cat};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-coverage-matrix"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn renaming_a_key_updates_foreign_keys_on_both_sides() {
    let state = replay(&["01_rename_keys.sql"]);
    let root = state.relation("public", "routing").unwrap();
    assert!(root.coverage.all_proven());
    assert!(root.partition_key.as_deref().unwrap().contains("area"));
    assert_eq!(
        root.unique_constraints["routing_unique"].columns,
        ["area", "payload"]
    );
    assert_eq!(root.foreign_keys["routing_region_fkey"].columns, ["area"]);
    let leaf = state.relation("public", "routing_leaf").unwrap();
    assert!(leaf.coverage.all_proven());
    assert_eq!(leaf.foreign_keys["routing_region_fkey"].columns, ["area"]);
    assert_eq!(
        leaf.unique_constraints["routing_leaf_region_payload_key"].columns,
        ["area", "payload"]
    );
    let receipts = state.relation("public", "receipts").unwrap();
    assert_eq!(
        receipts.foreign_keys["receipt_route"].referenced_columns,
        ["area", "payload"]
    );
    let ticket = state.relation("public", "ticket").unwrap();
    assert_eq!(ticket.primary_key.as_ref().unwrap().columns, ["id"]);
    assert_eq!(
        state.sequences[&("public".into(), "ticket_old_id_seq".into())].owned_by,
        Some(("public".into(), "ticket".into(), "id".into()))
    );
    assert_eq!(
        state.sequences[&("public".into(), "independent_sequence".into())].owned_by,
        None
    );
}

#[test]
fn local_constraint_mutations_preserve_an_ordinary_inheritance_child() {
    let state = replay(&["02_validate_local.sql"]);
    let parent = state.relation("public", "validation_source").unwrap();
    assert!(parent.coverage.all_proven());
    assert!(parent.foreign_keys["validation_fk"].validated);
    assert!(parent.check_constraints.is_empty());
    let child = state.relation("public", "validation_child").unwrap();
    assert!(child.coverage.all_proven());
    assert!(child.foreign_keys.is_empty());
    assert!(child.check_constraints.is_empty());
}

#[test]
fn uncertain_constraint_drop_only_invalidates_incoming_foreign_keys() {
    const SETUP: &str = "03_unresolved_setup.sql";
    const ALTER: &str = "04_unresolved_alter.sql";
    let before = replay(&[SETUP]);
    assert_eq!(
        before.coverage("public", "observed_ref", Cat::Constraints),
        Some(&CategoryCoverage::Proven)
    );
    let after = replay(&[SETUP, ALTER]);
    let child = after.relation("public", "observed_child").unwrap();
    assert!(child.inherited_from.is_empty());
    assert!(!child.coverage.partitions.is_proven());
    assert!(child.coverage.constraints.is_proven());
    assert!(child.coverage.columns.is_proven());
    let referencing = after.relation("public", "observed_ref").unwrap();
    assert!(referencing.coverage.columns.is_proven());
    assert!(referencing.coverage.indexes.is_proven());
    assert!(matches!(
        referencing.coverage.constraints,
        CategoryCoverage::Unknown { ref file, line: 2, .. } if file == ALTER
    ));
    assert!(after
        .relation("public", "observed_root")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn unseen_partition_mutations_do_not_invent_a_child_relation() {
    const SETUP: &str = "03_unresolved_setup.sql";
    for file in ["05_unresolved_attach.sql", "06_unresolved_detach.sql"] {
        let state = replay(&[SETUP, file]);
        let root = state.relation("public", "observed_root").unwrap();
        assert!(!root.coverage.partitions.is_proven(), "{file}");
        assert!(root.coverage.columns.is_proven(), "{file}");
        assert!(
            state.relation("public", "external_partition").is_none(),
            "{file}"
        );
        let opaque = state.opaque_statements.last().unwrap();
        assert_eq!(opaque.file, file);
        assert_eq!(opaque.line, 1);
        assert!(opaque.categories.contains(&Cat::Indexes));
    }
}

#[test]
fn partition_index_names_disambiguate_repeated_expression_labels() {
    let state = replay(&["07_expression_index_names.sql"]);
    let leaf = state.relation("public", "indexed_routes_leaf").unwrap();
    assert!(leaf.coverage.indexes.is_proven());
    let index = &leaf.indexes["indexed_routes_leaf_lower_expr_expr1_idx"];
    assert_eq!(index.keys.len(), 3);
    assert_eq!(
        index.partition_of,
        Some((
            "public".into(),
            "indexed_routes".into(),
            "routes_lookup".into()
        ))
    );
}

#[test]
fn attaching_a_partition_does_not_guess_constraint_backed_index_lineage() {
    let state = replay(&["08_unproven_partition_index.sql"]);
    let partition = state.relation("public", "uncertain_archive").unwrap();
    assert_eq!(
        partition.partition_of,
        Some(("public".into(), "uncertain_routes".into()))
    );
    assert!(partition.coverage.partitions.is_proven());
    assert!(!partition.coverage.indexes.is_proven());
    assert!(!partition.coverage.constraints.is_proven());
    assert_eq!(partition.indexes.len(), 1);
    assert_eq!(
        partition.indexes["uncertain_archive_pkey"].partition_of,
        None
    );
    assert!(state
        .relation("public", "uncertain_routes")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
}

#[test]
fn an_absent_conditional_rename_is_distinguished_from_incomplete_history() {
    const ALTER: &str = "09_conditional_absent_targets.sql";
    let omitted = replay(&[ALTER]);
    assert!(omitted.opaque_statements.is_empty());
    let state = replay(&["03_unresolved_setup.sql", ALTER]);
    let changes: Vec<_> = state
        .opaque_statements
        .iter()
        .filter(|record| record.file == ALTER)
        .map(|record| (record.line, &record.target, record.categories.as_slice()))
        .collect();
    assert_eq!(
        changes,
        [(
            1,
            &None,
            &[
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
                Cat::Rls,
                Cat::Partitions
            ][..],
        ),]
    );
}

#[test]
fn altering_to_a_qualified_enum_preserves_binding_on_existing_partitions() {
    let state = replay(&["10_enum_type_scope.sql"]);
    for table in ["independent", "root", "child"] {
        let relation = state.relation("scoped_type", table).unwrap();
        assert!(relation.coverage.all_proven(), "{table}");
        let column = relation
            .columns
            .iter()
            .find(|col| col.name == "state")
            .unwrap();
        assert_eq!(column.data_type, "scoped_type.\"RouteState\"");
        assert_eq!(
            column.enum_type,
            Some(("scoped_type".into(), "RouteState".into()))
        );
    }
}
