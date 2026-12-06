use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{CategoryCoverage, SchemaCoverageCategory as Cat};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-partition-dependencies"), files);
    let refs: Vec<_> = loaded
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn attaching_nested_partition_reuses_foreign_keys_and_detach_keeps_them_local() {
    let attached = replay(&["1_nested_partitions.sql"]);
    assert!(attached.opaque_statements.is_empty());
    let regional = attached.relation("public", "regional_stock").unwrap();
    let warehouse = attached.relation("public", "warehouse").unwrap();

    assert_eq!(
        regional.partition_of,
        Some(("public".into(), "stock".into()))
    );
    assert_eq!(regional.foreign_keys.len(), 1);
    assert_eq!(
        regional.foreign_keys["local_account_fk"].partition_of,
        Some(("public".into(), "stock".into(), "account_fk".into()))
    );
    assert_eq!(warehouse.foreign_keys.len(), 1);
    assert_eq!(
        warehouse.foreign_keys["local_account_fk"].partition_of,
        Some((
            "public".into(),
            "regional_stock".into(),
            "local_account_fk".into()
        ))
    );
    assert!(!regional.check_constraints["id_range"].local);
    assert_eq!(regional.check_constraints["id_range"].inheritance_count, 1);
    assert_eq!(
        regional.triggers["touch"].inherited_from,
        Some(("public".into(), "stock".into()))
    );
    assert_eq!(
        warehouse.triggers["touch"].inherited_from,
        Some(("public".into(), "regional_stock".into()))
    );
    let regional_index = &regional.indexes["regional_stock_lower_expr_payload_idx"];
    assert_eq!(
        regional_index.partition_of,
        Some(("public".into(), "stock".into(), "stock_lookup".into()))
    );
    assert_eq!(regional_index.include_columns, ["payload"]);
    assert_eq!(
        warehouse.indexes["warehouse_lower_expr_payload_idx"].partition_of,
        Some((
            "public".into(),
            "regional_stock".into(),
            regional_index.name.clone()
        ))
    );

    let detached = replay(&["1_nested_partitions.sql", "2_detach_partition.sql"]);
    assert!(detached.opaque_statements.is_empty());
    let regional = detached.relation("public", "regional_stock").unwrap();
    let warehouse = detached.relation("public", "warehouse").unwrap();
    assert_eq!(regional.partition_of, None);
    assert_eq!(regional.foreign_keys["local_account_fk"].partition_of, None);
    assert_eq!(
        regional.indexes["regional_stock_lower_expr_payload_idx"].partition_of,
        None
    );
    assert!(regional.columns[0].local && !regional.columns[0].nullable);
    assert_eq!(regional.columns[0].inheritance_count, 0);
    assert!(regional.check_constraints["id_range"].local);
    assert_eq!(regional.check_constraints["id_range"].inheritance_count, 0);
    assert_eq!(
        warehouse.foreign_keys["local_account_fk"].referenced_table,
        "accounts"
    );
    assert_eq!(warehouse.columns[0].inheritance_count, 1);
    assert!(regional.triggers.is_empty());
    assert!(warehouse.triggers.is_empty());
}

#[test]
fn an_unattached_leaf_index_withholds_parent_index_evidence_until_attached() {
    let incomplete = replay(&["3_incomplete_index_tree.sql"]);
    assert!(incomplete.opaque_statements.is_empty());
    for (table, line) in [("events", 4), ("region_events", 5)] {
        assert!(matches!(
            incomplete.coverage("public", table, Cat::Indexes),
            Some(CategoryCoverage::Unknown { file, line: at, .. })
                if file == "3_incomplete_index_tree.sql" && *at == line
        ));
        assert_eq!(
            incomplete.coverage("public", table, Cat::Partitions),
            Some(&CategoryCoverage::Proven)
        );
    }

    let complete = replay(&["3_incomplete_index_tree.sql", "4_complete_index_tree.sql"]);
    assert!(complete.opaque_statements.is_empty());
    for table in ["events", "region_events", "local_events"] {
        assert!(complete
            .relation("public", table)
            .unwrap()
            .coverage
            .all_proven());
    }
    let leaf = complete.relation("public", "local_events").unwrap();
    assert_eq!(
        leaf.indexes["local_events_id"].partition_of,
        Some((
            "public".into(),
            "region_events".into(),
            "region_events_id".into()
        ))
    );
}

#[test]
fn no_inherit_keeps_columns_and_constraints_when_the_former_parent_changes() {
    let state = replay(&["5_remove_inheritance.sql"]);
    assert!(state.opaque_statements.is_empty());
    assert!(!state.has_descendants("public", "parent"));
    let child = state.relation("public", "child").unwrap();
    assert!(child.coverage.all_proven());
    assert!(child.inherited_from.is_empty());
    assert_eq!(child.columns[1].name, "amount");
    assert!(child.columns[1].local);
    assert_eq!(child.columns[1].inheritance_count, 0);
    assert_eq!(child.check_constraints.len(), 1);
    assert!(child.check_constraints["amount_check"].local);
    assert_eq!(child.check_constraints["amount_check"].inheritance_count, 0);
    let parent = state.relation("public", "parent").unwrap();
    assert_eq!(parent.columns.len(), 1);
    assert!(parent.check_constraints["local_check"].no_inherit);
}

#[test]
fn external_baseline_dependencies_withhold_only_the_affected_facts() {
    let state = replay(&["6_external_schema.sql"]);
    let expected = [
        ("audit_log", Cat::Constraints, 6),
        ("sites", Cat::Triggers, 9),
        ("local_site", Cat::Triggers, 9),
        ("pending_site", Cat::Triggers, 9),
        ("legacy_site", Cat::Partitions, 13),
    ];
    for (table, category, line) in expected {
        let relation = state.relation("public", table).unwrap();
        assert!(
            matches!(
                relation.coverage.category(category),
                CategoryCoverage::Unknown { file, line: at, .. }
                    if file == "6_external_schema.sql" && *at == line
            ),
            "{table}: {:?}",
            relation.coverage.category(category)
        );
        for other in Cat::ALL.into_iter().filter(|other| *other != category) {
            assert!(
                relation.coverage.category(other).is_proven(),
                "{table}.{other:?}"
            );
        }
    }
    assert!(state
        .relation("public", "retained")
        .unwrap()
        .coverage
        .all_proven());
    assert!(state
        .relation("public", "audit_log")
        .unwrap()
        .foreign_keys
        .is_empty());
}

#[test]
fn unresolved_partition_events_record_an_unknown_target_once_per_statement() {
    let state = replay(&["9_external_partition.sql"]);
    assert_eq!(
        state
            .opaque_statements
            .iter()
            .map(|statement| (statement.line, &statement.target))
            .collect::<Vec<_>>(),
        [(5, &None), (6, &None)]
    );
    for name in ["sites", "local_site", "retained"] {
        let relation = state.relation("public", name).unwrap();
        for category in [
            Cat::Partitions,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Triggers,
        ] {
            assert!(
                !relation.coverage.category(category).is_proven(),
                "{name}.{category:?}"
            );
        }
        assert!(relation.coverage.columns.is_proven());
        assert!(relation.coverage.rls.is_proven());
    }
}

#[test]
fn unresolved_index_attachment_targets_narrow_index_uncertainty_where_possible() {
    let known = replay(&["10_external_indexes.sql"]);
    assert_eq!(known.opaque_statements.len(), 1);
    assert_eq!(
        known.opaque_statements[0].target,
        Some(("public".into(), "sites".into()))
    );
    assert!(!known
        .relation("public", "sites")
        .unwrap()
        .coverage
        .indexes
        .is_proven());
    assert!(known
        .relation("public", "retained")
        .unwrap()
        .coverage
        .all_proven());

    let unknown = replay(&["11_external_index_owner.sql"]);
    assert_eq!(unknown.opaque_statements.len(), 1);
    assert_eq!(unknown.opaque_statements[0].target, None);
    let retained = unknown.relation("public", "retained").unwrap();
    assert!(!retained.coverage.indexes.is_proven());
    assert!(retained.coverage.constraints.is_proven());
}

#[test]
fn cascade_from_a_qualified_relation_withholds_dependent_expression_evidence() {
    let state = replay(&["7_drop_expression_dependencies.sql"]);
    assert!(state.relation("discarded", "target").is_none());
    assert!(state
        .relation("retained", "target")
        .unwrap()
        .coverage
        .all_proven());
    assert!(state
        .relation("public", "keeps_default")
        .unwrap()
        .coverage
        .all_proven());
    for (table, category) in [
        ("uses_default", Cat::Columns),
        ("uses_type", Cat::Columns),
        ("uses_check", Cat::Constraints),
        ("uses_index", Cat::Indexes),
        ("uses_predicate", Cat::Indexes),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(
            matches!(
                relation.coverage.category(category),
                CategoryCoverage::Unknown { file, line: 21, .. }
                    if file == "7_drop_expression_dependencies.sql"
            ),
            "{table}: {:?}",
            relation.coverage.category(category)
        );
        for other in Cat::ALL.into_iter().filter(|other| *other != category) {
            assert!(
                relation.coverage.category(other).is_proven(),
                "{table}.{other:?}"
            );
        }
    }
}

#[test]
fn sequence_cascade_withholds_expression_indexes_but_keeps_plain_index_evidence() {
    let state = replay(&["8_sequence_unknown_dependencies.sql"]);
    assert!(state.sequences.is_empty());
    assert!(matches!(
        state.coverage("public", "ticket_allocator", Cat::Columns),
        Some(CategoryCoverage::Unknown { file, line: 6, .. })
            if file == "8_sequence_unknown_dependencies.sql"
    ));
    assert!(matches!(
        state.coverage("public", "prior_ticket", Cat::Indexes),
        Some(CategoryCoverage::Unknown { file, line: 6, .. })
            if file == "8_sequence_unknown_dependencies.sql"
    ));
    assert!(state
        .relation("public", "retained")
        .unwrap()
        .coverage
        .all_proven());
}
