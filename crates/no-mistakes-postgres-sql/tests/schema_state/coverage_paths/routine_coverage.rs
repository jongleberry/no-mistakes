use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Cat, SqlSchemaEventKind as Kind};

#[test]
fn unsupported_routine_drops_bound_inventory_gaps_without_changing_relation_categories() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["routine-drop-inventory.sql"]);
    let (file, facts) = &loaded[0];
    assert!(facts.ddl_facts().schema_events.iter().any(|event| {
        matches!(&event.kind, Kind::CreateSchema { name, conditional: true } if name == "conditional_app")
    }));
    let state = SchemaState::from_named_files(&[(file.as_str(), facts)]);
    let routine_gaps: Vec<_> = state
        .opaque_statements
        .iter()
        .enumerate()
        .filter(|(index, _)| state.opaque_routine_applies(*index, None).is_some())
        .collect();
    assert_eq!(
        routine_gaps
            .iter()
            .map(|(_, gap)| (gap.line, gap.categories.as_slice()))
            .collect::<Vec<_>>(),
        [
            (2, &[][..]),
            (3, &[][..]),
            (4, Cat::ALL.as_slice()),
            (5, Cat::ALL.as_slice()),
            (14, &[][..]),
            (33, &[][..]),
            (34, &[][..]),
        ]
    );
    for schema in [
        None,
        Some("public"),
        Some("existing_app"),
        Some("unmodeled_app"),
        Some("rolled_back"),
        Some("conditional_app"),
        Some("moved_into"),
        Some("renamed_into"),
    ] {
        assert_eq!(
            state.opaque_routine_applies(routine_gaps[0].0, schema),
            Some(schema.is_none_or(|name| matches!(name, "public" | "moved_into"))),
            "{schema:?}"
        );
        assert_eq!(
            state.opaque_routine_applies(routine_gaps[2].0, schema),
            Some(true),
            "{schema:?}"
        );
    }
    for &(index, _) in &routine_gaps[..4] {
        assert_eq!(
            state.opaque_routine_applies(index, Some("NewApp")),
            Some(false)
        );
    }
    assert_eq!(
        state.opaque_routine_applies(routine_gaps[4].0, Some("NewApp")),
        Some(true)
    );
    assert!(state
        .functions
        .keys()
        .any(|key| key.schema == "moved_into" && key.name == "surviving"));
    assert!(!state
        .functions
        .keys()
        .any(|key| key.schema == "public" && key.name == "surviving"));
    let [qualified, mixed] = &routine_gaps[5..] else {
        panic!("expected two multi-target routine drops");
    };
    for schema in ["Archive", "archive"] {
        assert_eq!(
            state.opaque_routine_applies(qualified.0, Some(schema)),
            Some(true)
        );
    }
    assert_eq!(
        state.opaque_routine_applies(qualified.0, Some("public")),
        Some(false)
    );
    assert_eq!(
        state.opaque_routine_applies(mixed.0, Some("public")),
        Some(true)
    );
}

#[test]
fn serialized_routine_only_gap_preserves_relation_coverage() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/adjacent-quoted/replay.sql"
    ));
    let facts = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("replay.sql", &facts)]);
    let wire = serde_json::to_value(&state).unwrap();
    assert_eq!(wire["routine_only_gaps"], 1);

    let restored: SchemaState = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&restored).unwrap(), wire);
    assert_eq!(restored.opaque_routine_applies(0, Some("app")), Some(true));
    assert!(!restored.has_relation_opacity());

    let empty = serde_json::to_value(SchemaState::default()).unwrap();
    assert!(empty.get("routine_only_gaps").is_none());
}

#[test]
fn opaque_execute_invalidates_new_schema_provenance() {
    let state = replay("routine-drop-dynamic-schema.sql");
    assert_eq!(
        state.opaque_routine_applies(0, Some("relocated")),
        Some(true)
    );
    assert!(state.opaque_statements.iter().any(|gap| gap.line == 3));
}

#[test]
fn uncertain_function_cascade_withholds_partition_scope() {
    let state = replay("routine_partition_expression_cascade.sql");
    let partitioned = state.relation("public", "uncertain_partition_key").unwrap();
    assert!(!partitioned.coverage.partitions.is_proven());
    assert!(!partitioned.coverage.columns.is_proven());
    assert!(!partitioned.coverage.indexes.is_proven());
    let retained = state.relation("public", "retained_after_cascade").unwrap();
    assert!(retained.coverage.all_proven());
}

#[test]
fn skipped_function_drop_keeps_the_trigger_as_a_candidate() {
    let state = replay("routine_cascade_evidence.sql");
    let triggered = state.relation("public", "affected_trigger").unwrap();
    assert!(triggered.triggers.contains_key("affected_trigger"));
    assert!(!triggered.coverage.triggers.is_proven());
    assert!(state.functions.iter().any(|(key, routine)| {
        key.name == "affected_trigger_fn" && !routine.has_proven_identity()
    }));
    assert!(!state
        .enums
        .contains_key(&("public".into(), "no_dependents".into())));
}

#[test]
fn enum_label_renames_after_conditional_label_changes_stay_uncertain() {
    let state = replay("routine_cascade_evidence.sql");
    for name in ["rename_when_known", "rename_after_move"] {
        assert!(!state.enums[&("public".into(), name.into())].has_proven_values());
    }
}

#[test]
fn catalog_type_aliases_and_bigint_literals_match_routine_identities() {
    let state = replay("routine_type_signatures.sql");
    for (name, data_type) in [
        ("system_character", "\"char\"[]"),
        ("system_bits", "bit varying"),
        ("system_clock", "time without time zone"),
        ("system_date_time", "timestamp without time zone"),
    ] {
        assert!(
            state.functions.iter().any(|(key, routine)| {
                key.name == name
                    && key.argument_types == [data_type]
                    && routine.has_proven_identity()
            }),
            "{name}"
        );
    }
    for view in ["wide_integer_expression", "typed_integer_expression"] {
        assert!(state.relation("public", view).is_none(), "{view}");
    }
    assert!(state
        .relation("public", "current_role_expression")
        .is_some());

    let table = state.relation("public", "variable_bit_example").unwrap();
    assert_eq!(table.columns[0].data_type, "bit varying");
    assert_eq!(table.columns[1].data_type, "character varying");
    assert_eq!(table.columns[2].data_type, "bigint");
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn conditional_local_path_withholds_both_enum_candidates_until_commit() {
    let state = replay("routine_cascade_evidence.sql");
    for schema in ["public", "alternate_routines"] {
        assert!(
            !state.enums[&(schema.into(), "conditional_path_labels".into())].has_proven_values()
        );
    }
    assert!(state.enums[&("public".into(), "later_visible_labels".into())].has_proven_values());
}

#[test]
fn skipping_an_external_function_drop_withholds_local_dependents() {
    let state = replay("routine_cascade_partial_history.sql");
    for (name, proven) in [
        ("depends_on_external", false),
        ("independent_routine", true),
    ] {
        assert!(
            state.functions.iter().any(|(key, routine)| {
                key.name == name && routine.has_proven_identity() == proven
            }),
            "{name}"
        );
    }
    let view = state.relation("public", "depends_on_local").unwrap();
    assert!(!view.view.as_ref().unwrap().has_proven_definition());
    let index = &state.relation("public", "earlier").unwrap().indexes["earlier_id_idx"];
    assert_eq!(index.comment.as_deref(), Some("managed index"));
    let sequence = &state.sequences[&("public".into(), "earlier_id_seq".into())];
    assert_eq!(sequence.comment.as_deref(), Some("managed sequence"));
}
