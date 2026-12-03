use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::{CategoryCoverage, SchemaCoverageCategory as Cat, SchemaState};

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)])
}

#[test]
fn unknown_search_path_blocks_unqualified_references_and_preserves_qualified_changes() {
    let state = replay("coverage_scope_unknown_path.sql");
    let observed = state
        .opaque_statements
        .iter()
        .map(|statement| {
            (
                statement.line,
                statement.target.as_ref(),
                statement.categories.as_slice(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        observed,
        vec![
            (8, None, Cat::ALL.as_slice()),
            (9, None, Cat::ALL.as_slice()),
            (10, None, &[Cat::Columns, Cat::Constraints, Cat::Indexes]),
            (11, None, &[Cat::Columns, Cat::Constraints, Cat::Indexes]),
            (12, None, Cat::ALL.as_slice()),
            (13, None, Cat::ALL.as_slice()),
            (
                14,
                None,
                &[
                    Cat::Partitions,
                    Cat::Columns,
                    Cat::Constraints,
                    Cat::Indexes,
                    Cat::Triggers
                ],
            ),
            (15, None, &[Cat::Indexes]),
            (16, None, &[Cat::Indexes]),
            (17, None, &[Cat::Indexes, Cat::Constraints]),
            (18, None, &[Cat::Constraints, Cat::Indexes]),
            (19, None, &[Cat::Columns]),
            (20, None, &[Cat::Constraints]),
            (21, None, &[Cat::Rls]),
            (22, None, &[Cat::Rls]),
        ]
    );
    assert!(state.relation("public", "new_partition").is_none());
    assert!(state.relation("public", "inline_reference").is_none());
    let items = state.relation("public", "items").unwrap();
    assert_eq!(items.columns.len(), 1);
    assert!(items.foreign_keys.is_empty());
    assert!(!items.check_constraints["positive"].validated);
    assert_eq!(items.columns[0].comment, None);
    assert_eq!(
        items.indexes.keys().map(String::as_str).collect::<Vec<_>>(),
        ["items_id_idx"]
    );
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "new_seq".into())));

    let qualified = state.relation("public", "proven_table").unwrap();
    assert!(qualified.coverage.all_proven());
    assert_eq!(qualified.foreign_keys.len(), 3);
    assert_eq!(qualified.columns[1].comment.as_deref(), Some("qualified"));
    for (sequence, column) in [("proven_seq", "id"), ("existing_seq", "proven_id")] {
        assert_eq!(
            state.sequences[&("public".into(), sequence.into())].owned_by,
            Some(("public".into(), "proven_table".into(), column.into()))
        );
    }
}

#[test]
fn recognized_unsupported_ddl_invalidates_only_its_schema_categories() {
    let file = "coverage_scope_unsupported.sql";
    let state = replay(file);
    let observed = state
        .opaque_statements
        .iter()
        .map(|statement| {
            (
                statement.line,
                statement.target.as_ref(),
                statement.categories.as_slice(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        observed,
        vec![
            (3, None, &[Cat::Indexes][..]),
            (4, None, Cat::ALL.as_slice()),
        ]
    );
    for (category, first_line) in [
        (Cat::Indexes, 3),
        (Cat::Triggers, 4),
        (Cat::Rls, 4),
        (Cat::Columns, 4),
    ] {
        assert!(matches!(
            state.coverage("public", "items", category),
            Some(CategoryCoverage::Unknown { file: source, line, .. })
                if source == file && *line == first_line
        ));
    }
    assert!(state
        .relation("public", "later")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn local_path_changes_apply_only_inside_explicit_and_chained_transactions() {
    let state = replay("coverage_scope_local_path.sql");
    assert!(state.opaque_statements.is_empty());
    let observed = state
        .relations
        .keys()
        .map(|(schema, name)| (schema.as_str(), name.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        observed,
        [
            ("app", "after_chained_transaction"),
            ("app", "after_local_set"),
            ("app", "after_local_set_config"),
            ("public", "during_chained_transaction"),
            ("public", "during_transaction"),
        ]
    );
}

#[test]
fn comments_on_unavailable_targets_preserve_the_modeled_relation() {
    let state = replay("coverage_scope_external_targets.sql");
    assert!(state.opaque_statements.is_empty());
    assert!(state.relation("public", "external_items").is_none());

    let items = state.relation("public", "items").unwrap();
    assert!(items.coverage.all_proven());
    assert_eq!(items.comment.as_deref(), Some("table information"));
    assert_eq!(items.columns.len(), 1);
    assert_eq!(items.columns[0].name, "id");
    assert_eq!(
        items.columns[0].comment.as_deref(),
        Some("column information")
    );
}

#[test]
fn replay_limits_unsupported_trigger_and_policy_recovery_to_their_categories() {
    use no_mistakes_postgres_sql::{extract_migration_facts, SqlUnanalyzableStatement};

    let file = "coverage_scope_recovered_metadata.sql";
    let source = std::fs::read_to_string(fixture_dir("edge-cases").join(file)).unwrap();
    let (table_sql, recovered_sql) = source.split_once('\n').unwrap();
    let mut extracted = extract_migration_facts(table_sql);
    let mut facts = extracted
        .ddl_projection
        .take()
        .map_or(extracted, |ddl| *ddl);
    // sqlparser handles these forms today. Supply recovery records at the replay boundary.
    facts
        .unanalyzable_statements
        .extend(
            recovered_sql
                .lines()
                .enumerate()
                .map(|(ordinal, sql)| SqlUnanalyzableStatement {
                    line: ordinal + 2,
                    column: 1,
                    head: sql.to_owned(),
                    valid_unsupported: true,
                    procedural_body: false,
                    source_order: vec![ordinal + 1],
                    insert_keyword_count: 0,
                    recovered_insert_count: 0,
                    has_top_level_not_exists: false,
                    schema_unanalyzable: true,
                    statement_unanalyzable: true,
                }),
        );

    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let coverage = &state.relation("public", "items").unwrap().coverage;
    for (category, line) in [(Cat::Triggers, 2), (Cat::Rls, 3)] {
        assert!(matches!(
            coverage.category(category),
            CategoryCoverage::Unknown { file: source, line: origin, .. }
                if source == file && *origin == line
        ));
    }
    for category in [
        Cat::Columns,
        Cat::Constraints,
        Cat::Indexes,
        Cat::Partitions,
    ] {
        assert_eq!(coverage.category(category), &CategoryCoverage::Proven);
    }
}

#[test]
fn qualified_table_changes_require_proven_type_resolution() {
    let state = replay("coverage_scope_type_resolution.sql");
    let membership = state.relation("public", "scope_membership").unwrap();
    assert_eq!(membership.columns[1].data_type, "text");
    assert_eq!(membership.columns.len(), 2);
    let proven = state.relation("public", "scope_proven").unwrap();
    assert_eq!(proven.columns.len(), 3);
    assert!(proven.columns[1].data_type.ends_with("scope_status"));
    assert_eq!(proven.columns[1].data_type, proven.columns[2].data_type);
    assert!(state.relation("public", "scope_skipped").is_none());
    assert!(state.relation("public", "scope_retained").is_some());
    assert!(state.relation("public", "scope_absent").is_none());
    assert!(state
        .relation("public", "scope_owner")
        .unwrap()
        .indexes
        .contains_key("scope_owner_id_idx"));
    assert_eq!(
        state
            .opaque_statements
            .iter()
            .map(|statement| statement.line)
            .collect::<Vec<_>>(),
        [8, 10, 12],
        "{:#?}",
        state.opaque_statements
    );
}

#[test]
fn opaque_index_facts_respect_qualification_and_unknown_ownership() {
    use no_mistakes_postgres_sql::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};

    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["coverage_scope_opaque_index.sql"],
    );
    let source = &loaded[0].1;
    for (schema, name, public_indexes_proven, scoped_indexes_proven) in [
        (None, "opaque_index", true, false),
        (Some("public"), "opaque_index", false, true),
        (Some("public"), "missing_index", false, false),
    ] {
        let mut facts = source.ddl_facts().clone();
        facts.schema_events.push(SqlSchemaEvent {
            line: 7,
            source_order: vec![7],
            kind: SqlSchemaEventKind::OpaqueIndex {
                name: SqlQualifiedName {
                    schema: schema.map(str::to_owned),
                    name: name.to_owned(),
                },
                reason: "unmodeled index mutation".into(),
            },
        });
        let replay = SchemaState::from_named_files(&[(&loaded[0].0, &facts)]);
        for (schema, expected) in [
            ("public", public_indexes_proven),
            ("index_scope", scoped_indexes_proven),
        ] {
            let relation = replay.relation(schema, "index_owner").unwrap();
            assert_eq!(
                relation.coverage.indexes.is_proven(),
                expected,
                "{name}, {schema}"
            );
            assert!(relation.coverage.columns.is_proven(), "{name}, {schema}");
            assert!(
                relation.indexes.contains_key("opaque_index"),
                "{name}, {schema}"
            );
        }
    }
}

#[test]
fn physical_ddl_keeps_distinct_opaque_scopes_and_qualified_changes() {
    let state = replay("coverage_partial_physical_ddl.sql");
    assert_eq!(state.opaque_statements.len(), 2);
    let table_ddl = &state.opaque_statements[0];
    assert_eq!(table_ddl.line, 9);
    assert_eq!(
        table_ddl.target,
        Some(("public".into(), "partial_physical".into()))
    );
    assert_eq!(
        table_ddl.categories,
        [Cat::Columns, Cat::Constraints, Cat::Indexes]
    );
    let index_ddl = &state.opaque_statements[1];
    assert_eq!(index_ddl.line, 11);
    assert_eq!(index_ddl.target, None);
    assert_eq!(index_ddl.categories, [Cat::Indexes]);

    let observer = state.relation("public", "physical_observer").unwrap();
    assert_eq!(observer.columns[1].name, "score");
    assert_eq!(
        observer
            .check_constraints
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["physical_observer_score_check", "physical_positive"]
    );
    assert!(observer.coverage.columns.is_proven());
    assert!(observer.coverage.constraints.is_proven());
    assert!(!observer.coverage.indexes.is_proven());
    assert_eq!(
        state.sequences[&("public".into(), "physical_owned".into())].owned_by,
        Some(("public".into(), "physical_observer".into(), "id".into()))
    );
    assert!(state
        .relation("public", "physical_later")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn retrying_a_conditional_routine_drop_keeps_other_overloads_proven() {
    let state = replay("coverage_conditional_routine_drop.sql");
    for (data_type, view, proven) in [
        ("integer", "integer_consumer", false),
        ("text", "text_consumer", true),
    ] {
        let (_, function) = state
            .functions
            .iter()
            .find(|(key, _)| key.name == "coverage_overload" && key.argument_types == [data_type])
            .unwrap();
        assert_eq!(function.has_proven_identity(), proven, "{data_type}");
        assert_eq!(
            state
                .relation("public", view)
                .unwrap()
                .view
                .as_ref()
                .unwrap()
                .has_proven_definition(),
            proven,
            "{view}"
        );
    }
}
