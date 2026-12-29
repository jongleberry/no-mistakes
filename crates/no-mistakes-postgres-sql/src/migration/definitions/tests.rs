use super::{record, Event};

#[test]
fn temporary_schema_functions_and_drops_are_ignored() {
    for sql in [
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0038-temp-function-first.sql"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0039-temp-function-second.sql"
        )),
    ] {
        let facts = crate::migration::extract_migration_facts(sql);
        assert!(facts.unanalyzable_statements.is_empty(), "{sql}");
        // Only calling the temporary helper is visible: it runs code the analysis cannot see.
        assert!(
            facts
                .definition_events
                .iter()
                .all(|event| matches!(event, Event::OpaqueExecution { can_end_transaction: false, .. })),
            "{:?}",
            facts.definition_events
        );
    }
}

#[test]
fn only_cascading_domain_and_operator_drops_reset_tracking() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/cascading-definition-drops.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    assert_eq!(
        facts
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::Reset))
            .count(),
        4
    );
}

#[test]
fn cascading_view_and_extension_drops_reset_definition_tracking() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0003.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    assert_eq!(
        facts
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::Reset))
            .count(),
        2
    );
}

#[test]
fn alter_function_is_positioned_after_a_procedural_barrier() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0017-domain-drop.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    assert!(matches!(
        facts.definition_events.as_slice(),
        [.., Event::Create { line: 5, .. }, Event::ResetFunctions]
    ));
}

#[test]
fn identity_changes_in_saved_migrations_are_explicit_barriers() {
    let fixtures = [
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0014-view-schema-move.sql"
        )), 2),
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0015-drop-partition-parent.sql"
        )), 0),
        (include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0016-type-rename.sql"
        )), 1),
    ];
    for (sql, expected_definition_resets) in fixtures {
        let facts = crate::migration::extract_migration_facts(sql);
        assert!(facts.unanalyzable_statements.is_empty(), "{sql}");
        assert!(
            !facts
                .definition_events
                .iter()
                .any(|event| matches!(event, Event::Reset)),
            "{sql}"
        );
        let definition_resets = facts
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::ResetDefinitions))
            .count();
        assert_eq!(definition_resets, expected_definition_resets, "{sql}");
        if expected_definition_resets == 0 {
            assert!(matches!(
                facts.definition_events.first(),
                Some(Event::DropTable { table, qualified: false }) if table == &["public", "review_parent"]
            ));
        }
    }
    let non_cascading = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-transactional-inheritance/migrations/0001.sql"
    )));
    assert!(non_cascading.unanalyzable_statements.is_empty());
    assert!(!non_cascading
        .definition_events
        .iter()
        .any(|event| matches!(event, Event::Reset)));
    assert_eq!(
        non_cascading
            .definition_events
            .iter()
            .filter(|event| matches!(event, Event::ResetDefinitions))
            .count(),
        4
    );
}

#[test]
fn call_barrier_and_temporary_table_lifetime_are_parsed() {
    let setup = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0023-call-setup.sql"
    )));
    let call = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0024-call-barrier.sql"
    )));
    let temporary = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0025-on-commit-drop.sql"
    )));
    assert!(setup.unanalyzable_statements.is_empty());
    assert!(call.unanalyzable_statements.is_empty());
    assert!(temporary.unanalyzable_statements.is_empty());
    assert!(matches!(
        setup.definition_events.as_slice(),
        [Event::Create { line: 1, .. }]
    ));
    assert!(matches!(
        call.definition_events.as_slice(),
        [
            Event::OpaqueExecution {
                can_end_transaction: true,
                line: 1
            },
            Event::Create { line: 2, .. }
        ]
    ));
    assert!(matches!(
        temporary.definition_events.as_slice(),
        [Event::TableCreated { .. }, Event::Create { .. }, Event::TransactionStart, Event::TemporaryTable { name, on_commit_drop: true }, Event::Create { unqualified_index_table: Some(table), .. }, Event::TransactionEnd { rolled_back: false, .. }]
            if name == "scratch" && table == name
    ));
}

#[test]
fn regular_temporary_tables_and_qualified_index_are_recognized() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0035-regular-temporary-tables.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    assert!(matches!(
        facts.definition_events.as_slice(),
        [
            Event::TransactionStart,
            Event::TemporaryTable { name: short, on_commit_drop: false },
            Event::TemporaryTable { name: long, on_commit_drop: false },
            Event::TransactionEnd { rolled_back: false, .. },
            Event::Create { unqualified_index_table: Some(short_index_table), .. },
            Event::Create { unqualified_index_table: Some(long_index_table), .. },
        ] if short == "scratch_short" && long == "Scratch Long"
            && short_index_table == short && long_index_table == long
    ));
}

#[test]
fn catalog_argument_spellings_resolve_to_the_same_signature() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/signature-catalog-types.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    let [Event::Create {
        definition: spelled,
        ..
    }, Event::Create {
        definition: catalog,
        ..
    }] = facts.definition_events.as_slice()
    else {
        panic!(
            "expected two function definitions: {:?}",
            facts.definition_events
        );
    };
    assert_eq!(spelled, catalog);
    assert_eq!(spelled.argument_types.as_ref().map(Vec::len), Some(17));
}

#[test]
fn search_path_resets_and_chained_transaction_boundaries_are_distinct() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/search-path-statements.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [
                Event::SearchPath {
                    default: false,
                    assignment: true,
                    local: false
                },
                Event::SearchPath {
                    default: false,
                    assignment: true,
                    local: true
                },
                Event::SearchPath {
                    default: true,
                    assignment: true,
                    local: false
                },
                Event::SearchPath {
                    default: true,
                    assignment: false,
                    local: false
                },
                Event::SearchPath {
                    default: true,
                    assignment: false,
                    local: false
                },
                Event::TransactionStart,
                Event::TransactionEnd {
                    chain: true,
                    rolled_back: false
                },
                Event::RollbackToSavepoint(savepoint),
                Event::TransactionEnd {
                    chain: true,
                    rolled_back: true
                },
                Event::TransactionEnd {
                    chain: false,
                    rolled_back: true
                },
            ] if savepoint == "setup"
        ),
        "{:?}",
        facts.definition_events
    );
}

#[test]
fn index_schemas_and_function_drop_signatures_keep_object_identity() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/definition-identity-controls.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [
                Event::Create { definition: index, unqualified_index_table: None, index_owner: Some(owner), line: 2 },
                Event::DropIndex(dropped_index),
                Event::Create { definition: function, line: 4, .. },
                Event::Drop(dropped_function),
                Event::DropFunction(dropped_name),
                Event::Reset,
            ] if index.name == ["pg_temp_tenant", "named_idx"] && dropped_index == &index.name
                && owner.table == ["pg_temp_tenant", "items"] && owner.columns.contains("id")
                && function.name == ["app", "lookup"]
                && function.argument_types.as_deref().is_some_and(|types| types == ["pg_catalog.int2"])
                && dropped_function == function && dropped_name == &function.name
        ),
        "{:?}",
        facts.definition_events
    );
}

#[test]
fn full_text_arguments_match_native_definitions_and_drop_signatures() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/full-text-definition-signatures.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [Event::Create { definition: native, .. }, Event::Create { definition: qualified, .. }, Event::Drop(dropped)]
                if native == qualified && dropped == native
                    && native.argument_types.as_deref().is_some_and(|types| types == ["pg_catalog.tsvector", "pg_catalog.tsquery[]"])
        ),
        "{:?}",
        facts.definition_events
    );
}

#[test]
fn unsupported_catalog_qualification_is_conservative_and_do_keeps_clause_lines() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/definition-projection-boundaries/definition-projection-boundaries.sql"
    )));
    assert!(matches!(
        facts.unanalyzable_statements.as_slice(),
        [failure] if failure.procedural_body && failure.line == 10
    ));
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [
                Event::TableCreated { table, qualified: true },
                Event::Create { line: 2, .. },
                Event::Reset,
                Event::Create { definition: function, line: 6, .. },
                Event::Drop(dropped),
                Event::OpaqueExecution { can_end_transaction: true, line: 8 },
            ] if table == &["public", "items"] && function == dropped
                && function.argument_types.as_deref().is_some_and(|types|
                    types == ["pg_catalog.line", "pg_catalog.line[]"])
        ),
        "{:?}",
        facts.definition_events
    );
    assert!(facts.clause_uses.iter().any(|clause| {
        clause.clause == crate::types::SqlPolicyClause::CreateExtensionVersion
            && clause.line == 10
            && clause.column == 1
    }));
}

#[test]
fn native_aliases_and_user_types_resolve_without_merging_distinct_signatures() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/signature-alias-boundaries.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [Event::Create { definition, .. }, Event::Drop(dropped)]
                if definition == dropped
                    && definition.argument_types.as_deref().is_some_and(|types| types == [
                        "pg_catalog.int4",
                        "pg_catalog.float4",
                        "pg_catalog.bpchar",
                        "pg_catalog.timestamptz",
                        "pg_catalog.bit",
                        "pg_catalog.int4[]",
                        "\"public\".\"_any\"",
                    ])
        ),
        "{:?}",
        facts.definition_events
    );
}

#[test]
fn unrepresentable_type_identity_skips_creates_and_treats_drops_as_barriers() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/definition-projection-boundaries/unsupported-definition-types.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty());
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [Event::Reset, Event::Create { definition, line: 5, .. }, Event::Drop(dropped)]
                if definition == dropped
        ),
        "{:?}",
        facts.definition_events
    );
}

#[test]
fn alter_identity_guards_preserve_same_named_indexes_and_reject_ambiguous_moves() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/definition-projection-boundaries/alter-definition-identity-boundaries.sql"
    )));
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [
                Event::TableCreated { table, qualified: true },
                Event::Create { definition, line: 2, .. },
                Event::Reset,
                Event::TableCreated { table: other, qualified: false },
                Event::Reset,
            ] if table == &["public", "items"]
                && other == &["public", "other"]
                && definition.name == ["public", "items_key"]
        ),
        "{:?}",
        facts.definition_events
    );
}

#[test]
fn savepoints_and_discard_become_session_events() {
    let statements = crate::parse_postgres_sql(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/session-statements.sql"
    )))
    .unwrap();
    let mut events = Vec::new();
    for statement in &statements {
        record(statement, 1, 0, &mut events);
    }
    assert!(
        matches!(
            events.as_slice(),
            [
                Event::Savepoint(created),
                Event::ReleaseSavepoint(released),
                Event::DiscardTemporary { all: false },
                Event::SearchPath {
                    default: true,
                    assignment: false,
                    local: false
                },
                Event::DiscardTemporary { all: true },
            ] if created == "Setup" && released == "setup"
        ),
        "{events:?}"
    );
}

#[test]
fn opaque_calls_and_cascading_foreign_drops_become_events() {
    let facts = crate::migration::extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-redundant-index/fixture/opaque-statements.sql"
    )));
    assert!(facts.unanalyzable_statements.is_empty(), "{facts:?}");
    assert!(
        matches!(
            facts.definition_events.as_slice(),
            [
                Event::OpaqueExecution { can_end_transaction: false, line: 2 },
                Event::OpaqueExecution { can_end_transaction: false, line: 3 },
                Event::OpaqueExecution { can_end_transaction: false, line: 5 },
                Event::OpaqueExecution { can_end_transaction: true, line: 7 },
                Event::Reset,
                Event::OpaqueExecution { can_end_transaction: false, line: 10 },
                Event::OpaqueExecution { can_end_transaction: false, line: 11 },
                Event::Create { definition, .. },
            ] if definition.name == ["public".to_owned(), "a".repeat(63)]
        ),
        "{:?}",
        facts.definition_events
    );
}
