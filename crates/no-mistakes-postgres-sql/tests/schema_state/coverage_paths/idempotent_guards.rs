#[test]
fn postgres_idempotent_guard_replays_and_validates_only_the_matching_constraint() {
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let root = idempotent_guard_fixture();
    let replay = |relative: &str| {
        let sql = std::fs::read_to_string(root.join(relative)).unwrap();
        let facts = extract_migration_facts(&sql);
        SchemaState::from_named_files(&[(relative, &facts)])
    };

    let matched = replay("migrations/001.sql");
    let books = &matched.relations[&("public".into(), "books".into())];
    let fk = &books.foreign_keys["books_shelf_fkey"];
    assert_eq!(fk.referenced_table, "shelves");
    assert!(fk.validated);
    assert!(matched.opaque_statements.is_empty());

    let mismatched = replay("conditional/001.sql");
    let books = &mismatched.relations[&("public".into(), "books".into())];
    assert!(books.foreign_keys.is_empty());
    assert!(!books.coverage.constraints.is_proven());
    assert!(books.coverage.columns.is_proven() && books.coverage.indexes.is_proven());
    let readers = &mismatched.relations[&("public".into(), "readers".into())];
    assert!(readers.coverage.all_proven());

    let multi = replay("multi-action/001.sql");
    let books = &multi.relations[&("public".into(), "books".into())];
    assert!(books.foreign_keys.is_empty());
    assert!(!books.coverage.columns.is_proven());
}

#[test]
fn postgres_idempotent_guard_matches_named_catalog_objects() {
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql =
        std::fs::read_to_string(idempotent_guard_fixture().join("catalog-lookups.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let books = &state.relations[&("public".into(), "books".into())];
    assert_eq!(books.primary_key.as_ref().unwrap().columns, ["id"]);
    assert!(books.check_constraints.contains_key("books_min_id"));
    assert!(books.indexes.contains_key("books_shelf_idx"));
    assert!(books.columns.iter().any(|column| column.name == "title"));
    assert!(state
        .relations
        .contains_key(&("public".into(), "shelves".into())));
    let readers = &state.relations[&("public".into(), "readers".into())];
    assert_eq!(readers.columns[0].name, "id");
}

#[test]
fn postgres_idempotent_guard_keeps_unsupported_predicates_conditional() {
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql = std::fs::read_to_string(idempotent_guard_fixture().join("unsupported-lookups.sql"))
        .unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let books = state.relation("public", "books").unwrap();
    assert!(books.check_constraints.is_empty());
    assert!(!books.coverage.columns.is_proven());
    assert!(!books.coverage.constraints.is_proven());
    assert_eq!(state.opaque_statements.len(), 14);
    assert!(state.opaque_statements.iter().all(|statement| {
        statement
            .target
            .as_ref()
            .is_some_and(|(schema, table)| schema == "public" && table == "books")
    }));
    assert!(state
        .relation("public", "readers")
        .unwrap()
        .coverage
        .all_proven());
}

fn idempotent_guard_fixture() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture")
}

#[test]
fn postgres_idempotent_guard_resolves_bare_catalog_at_statement_position() {
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql =
        std::fs::read_to_string(idempotent_guard_fixture().join("review-migration.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);

    for table in ["books", "issues"] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.unique_constraints.is_empty(), "{table}");
        assert!(!relation.coverage.constraints.is_proven(), "{table}");
    }
    assert!(state.opaque_statements.iter().any(|gap| {
        gap.target
            .as_ref()
            .is_some_and(|(schema, table)| schema == "public" && table == "missing")
    }));
}

fn replay_review_fixture(relative: &str) -> no_mistakes_postgres_sql::SchemaState {
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql = std::fs::read_to_string(idempotent_guard_fixture().join(relative)).unwrap();
    let facts = extract_migration_facts(&sql);
    SchemaState::from_named_files(&[(relative, &facts)])
}

#[test]
fn postgres_catalog_guards_require_a_proven_lookup_and_constraint_inventory() {
    let state = replay_review_fixture("review-guards.sql");
    assert!(state.relation("public", "guarded").is_none());
    let index_target = state.relation("public", "index_target").unwrap();
    assert!(index_target.indexes.is_empty());
    assert!(!index_target.coverage.indexes.is_proven());
    let index_child = state.relation("public", "index_child").unwrap();
    assert!(index_child.coverage.indexes.is_proven());
    let partition = state.relation("public", "index_partition").unwrap();
    assert!(!partition.coverage.indexes.is_proven());
    let native_table = state.relation("public", "native_guarded").unwrap();
    assert!(native_table.coverage.all_proven());
    assert_eq!(native_table.primary_key.as_ref().unwrap().columns, ["id"]);
    let native_index_table = state.relation("public", "native_index_target").unwrap();
    assert!(native_index_table.coverage.indexes.is_proven());
    assert!(!native_index_table.indexes["native_index"].unique);

    for table in ["required", "domain_guard", "child"] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.unique_constraints.is_empty(), "{table}");
        assert!(!relation.coverage.constraints.is_proven(), "{table}");
    }
    let trigger = state.relation("public", "trigger_guard").unwrap();
    assert!(trigger.triggers["custom_trigger"].syntax().is_constraint);
    assert!(trigger.unique_constraints.is_empty());
    assert!(trigger.coverage.constraints.is_proven());
    let ordinary = state.relation("public", "ordinary_trigger_guard").unwrap();
    assert_eq!(
        ordinary.unique_constraints["ordinary_trigger"].columns,
        ["id"]
    );
    assert!(state
        .relation("public", "only_child")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .relation("public", "restored")
        .unwrap()
        .primary_key
        .is_some());
    assert!(state.opaque_statements.iter().all(|gap| gap
        .target
        .as_ref()
        .is_none_or(|(schema, table)| schema != "public" || table != "restored")));
}

#[test]
fn postgres_guards_keep_constraint_names_when_inherited_columns_merge() {
    let state = replay_review_fixture("review-inherited-constraints.sql");
    for table in [
        "merged_value",
        "local_value",
        "overridden_value",
        "multiple_sources",
        "unnamed_override",
    ] {
        let relation = state.relation("replay_names", table).unwrap();
        assert!(relation.unique_constraints.is_empty(), "{table}");
        assert!(!relation.coverage.constraints.is_proven(), "{table}");
    }
    let restored = state.relation("replay_names", "dropped_child").unwrap();
    assert_eq!(
        restored.unique_constraints["removed_required"].columns,
        ["id"]
    );
}

#[test]
fn postgres_replacement_tables_do_not_reuse_retired_possible_bindings() {
    let state = replay_review_fixture("review-inheritance.sql");
    for table in ["rename_source", "drop_source"] {
        let restored = state.relation("public", table).unwrap();
        assert_eq!(restored.columns[0].name, "replacement", "{table}");
        assert!(restored.coverage.all_proven(), "{table}");
    }
}

#[test]
fn postgres_guards_withhold_uniqueness_for_colliding_inherited_names() {
    let state = replay_review_fixture("review-inherited-constraints.sql");
    let table = state.relation("replay_names", "colliding_child").unwrap();
    assert!(!table.columns[0].nullable);
    assert!(table.check_constraints.contains_key("inherited_required"));
    assert!(table.unique_constraints.is_empty());
    assert!(!table.coverage.constraints.is_proven());
}

#[test]
fn postgres_guards_keep_possible_edges_when_conditional_drops_free_names() {
    let state = replay_review_fixture("review-guards.sql");
    assert!(state
        .possible_inheritance_parents()
        .any(|(schema, table)| { schema == "public" && table == "recreation_parent" }));
    for table in ["recreation_index_target", "qualified_recreation_target"] {
        let relation = state.relation("public", table).unwrap();
        assert!(!relation.coverage.indexes.is_proven(), "{table}");
        assert!(relation.indexes.is_empty(), "{table}");
    }
}

#[test]
fn postgres_guards_use_later_index_proof_even_with_an_incomplete_inventory() {
    let state = replay_review_fixture("review-guards.sql");
    let owner = state.relation("public", "proven_index_owner").unwrap();
    assert!(!owner.coverage.indexes.is_proven());
    assert!(owner.indexes["definite_lookup"].proven);
    let target = state.relation("public", "proven_index_target").unwrap();
    assert!(target.coverage.indexes.is_proven());
    assert!(target.indexes.is_empty());
}

#[test]
fn postgres_guards_keep_inheritance_possible_when_a_sequence_can_be_removed() {
    let state = replay_review_fixture("review-sequence-occupancy.sql");
    let parents: std::collections::BTreeSet<_> = state
        .possible_inheritance_parents()
        .map(|(schema, table)| (schema.as_str(), table.as_str()))
        .collect();
    assert_eq!(
        parents,
        [("public", "drop_parent"), ("public", "owner_parent")].into()
    );
}

#[test]
fn postgres_replay_keeps_guarded_constraint_names_uncertain_after_collisions() {
    let state = replay_review_fixture("review-constraint-names.sql");
    let required = state.relation("public", "duplicate_required").unwrap();
    assert!(required.check_constraints.is_empty());
    let inherited = state.relation("public", "inherited_names").unwrap();
    assert!(inherited.check_constraints.is_empty());
    assert!(!inherited.coverage.constraints.is_proven());
    let uncertain = state.relation("public", "uncertain_names").unwrap();
    assert!(uncertain.check_constraints.contains_key("explicit"));
    assert_eq!(uncertain.unique_constraints.len(), 1);
    assert!(!uncertain.coverage.constraints.is_proven());
    assert!(state.relation("6328", "numeric_oid").is_none());
    assert!(state.relation("6328", "quoted_schema").is_some());
    let possible_parents: Vec<_> = state
        .possible_inheritance_parents()
        .map(|(_, table)| table.as_str())
        .collect();
    assert_eq!(possible_parents, ["conditional_view_parent"]);
}

#[test]
fn postgres_replay_withholds_facts_for_feasible_shadow_bindings() {
    let state = replay_review_fixture("review-shadow-bindings.sql");
    let later = state.relation("later", "items").unwrap();
    assert!(!later.coverage.columns.is_proven());
    assert!(!state
        .relation("middle", "referencing")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    for child in ["child", "second_child"] {
        let relation = state.relation("middle", child).unwrap();
        assert!(
            !relation.coverage.indexes.is_proven(),
            "{child}: {:?}",
            state.opaque_statements
        );
        assert!(!relation.coverage.partitions.is_proven(), "{child}");
    }
    assert!(state.opaque_statements.iter().any(|gap| {
        gap.target
            .as_ref()
            .is_some_and(|(schema, table)| schema == "earlier" && table == "external_child")
    }));
    let lookup = state.relation("public", "lookup_target").unwrap();
    assert!(lookup.indexes.is_empty());
    assert!(!lookup.coverage.indexes.is_proven());
    let shadow = state.relation("public", "temp_shadow").unwrap();
    assert!(shadow.unique_constraints.is_empty());
    assert!(!shadow.coverage.constraints.is_proven());
    assert!(state
        .relation("public", "untouched")
        .unwrap()
        .coverage
        .all_proven());
    assert!(state
        .possible_inheritance_parents()
        .any(|(schema, table)| { schema == "middle" && table == "inheritance_parent" }));
}

#[test]
fn postgres_replay_recreates_a_name_freed_by_repeated_drops() {
    let state = replay_review_fixture("review-drop-and-inherit.sql");
    assert_eq!(
        state
            .relation("app", "items")
            .unwrap()
            .primary_key
            .as_ref()
            .unwrap()
            .columns,
        ["id"]
    );
    assert!(!state
        .relation("archive", "items")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}

#[test]
fn postgres_replay_keeps_unresolved_inheritance_gaps_on_the_child() {
    use no_mistakes_postgres_sql::SchemaCoverageCategory;
    let state = replay_review_fixture("review-drop-and-inherit.sql");
    assert!(state.opaque_statements.iter().any(|gap| {
        gap.categories.contains(&SchemaCoverageCategory::Partitions)
            && gap
                .target
                .as_ref()
                .is_some_and(|(schema, name)| schema == "public" && name == "child")
    }));
    assert!(state
        .relation("public", "untouched")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn postgres_guards_recognize_a_check_despite_an_uncertain_standalone_index_name() {
    let state = replay_review_fixture("review-drop-and-inherit.sql");
    let relation = state.relation("public", "named_check").unwrap();
    assert!(relation.indexes.contains_key("named_check_id_idx"));
    assert!(relation.coverage.constraints.is_proven());
    assert!(relation.unique_constraints.is_empty());
}

#[test]
fn postgres_replay_retires_reversed_possible_inheritance_edges() {
    let state = replay_review_fixture("review-inheritance-reversal.sql");
    let parents: std::collections::BTreeSet<_> = state
        .possible_inheritance_parents()
        .map(|(schema, table)| (schema.as_str(), table.as_str()))
        .collect();
    assert_eq!(
        parents,
        [
            ("archive", "interrupted_parent"),
            ("earlier", "interrupted_parent"),
            ("earlier", "other_parent"),
            ("middle", "interrupted_parent"),
            ("middle", "other_parent"),
        ]
        .into()
    );
}

#[test]
fn postgres_replay_preserves_feasible_rename_destinations_after_a_shadowed_drop() {
    let state = replay_review_fixture("review-drop-and-inherit.sql");
    for schema in ["app", "archive"] {
        assert!(state.relation(schema, "possible_destination").is_none());
        assert!(state.opaque_statements.iter().any(|gap| {
            gap.target
                .as_ref()
                .is_some_and(|(owner, name)| owner == schema && name == "possible_destination")
        }));
    }
}

#[path = "replay_lifecycle.rs"]
mod replay_lifecycle;

#[test]
fn postgres_idempotent_guard_preserves_only_current_schema_evidence() {
    let state = replay_review_fixture("review-replay-gaps.sql");
    assert!(!state
        .relation("public", "items")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .relation("public", "readers")
        .unwrap()
        .coverage
        .all_proven());
    assert!(!state.opaque_statements.iter().any(|gap| {
        gap.target
            .as_ref()
            .is_some_and(|(_, name)| matches!(name.as_str(), "readers" | "removed"))
    }));
    for target in [
        "reader_children",
        "missing_columns",
        "missing_indexes",
        "concurrent_entries",
    ] {
        assert!(
            state.opaque_statements.iter().any(|gap| {
                gap.target
                    .as_ref()
                    .is_some_and(|(schema, name)| schema == "public" && name == target)
            }),
            "{target}: {:?}",
            state.opaque_statements
        );
    }
    let concurrent = state.relation("public", "concurrent_entries").unwrap();
    assert!(concurrent.indexes.is_empty());
    assert!(!concurrent.coverage.indexes.is_proven());
}

#[test]
fn postgres_replay_keeps_routine_scope_when_an_earlier_table_gap_is_retired() {
    let state = replay_review_fixture("review-retired-routine-gap.sql");
    assert_eq!(state.opaque_statements.len(), 2);
    assert_eq!(state.opaque_routine_applies(0, Some("public")), Some(false));
    assert_eq!(state.opaque_routine_applies(0, Some("staging")), Some(true));
    for schema in ["staging", "archive", "final_archive"] {
        assert_eq!(state.opaque_routine_applies(1, Some(schema)), Some(true));
    }
    assert_eq!(state.opaque_routine_applies(1, Some("public")), Some(false));
}

#[path = "final_review_bindings.rs"]
mod final_review_bindings;

#[test]
fn conditional_partition_keeps_fallback_constraint_drop_feasible() {
    let state = replay_review_fixture("review-conditional-partition.sql");
    assert!(!state
        .relation("public", "items")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .relation("public", "readers")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn partition_replacements_record_proven_and_feasible_inheritance_parents() {
    let state = replay_review_fixture("review-partition-rename-inherits.sql");
    let parents: std::collections::BTreeSet<_> = state.possible_inheritance_parents().collect();
    for (schema, name) in [
        ("public", "accounts"),
        ("public", "readers"),
        ("staging", "readers"),
    ] {
        assert!(
            parents.contains(&(schema.into(), name.into())),
            "{parents:?}"
        );
    }
}

#[test]
fn foreign_replacement_cascades_retire_only_exhausted_parent_bindings() {
    let state = replay_review_fixture("review-foreign-replacement-inherits.sql");
    let events = state.relation("public", "events").unwrap();
    assert!(events.coverage.all_proven());
    assert_eq!(events.columns[0].name, "replacement_id");

    let fallback = state.relation("public", "fallback_events").unwrap();
    assert!(fallback.may_be_absent());
    assert_eq!(
        fallback
            .possible_replacement_parents()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        [("public".into(), "shadow_parent".into())].into(),
    );
}

#[test]
fn cascades_keep_replacements_with_untracked_renamed_or_detached_parents() {
    let state = replay_review_fixture("review-surviving-inheritance-replacements.sql");
    for table in ["role_events", "renamed_events", "detached_events"] {
        let relation = state.relation("public", table).unwrap();
        assert!(!relation.coverage.constraints.is_proven(), "{table}");
        assert!(relation.primary_key.is_none(), "{table}");
    }
    let retired = state.relation("public", "retired_events").unwrap();
    assert!(retired.coverage.all_proven(), "{retired:?}");
    assert_eq!(retired.columns[0].name, "fresh_id");
}
