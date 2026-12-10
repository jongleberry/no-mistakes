#[test]
fn postgres_idempotent_guard_uncertainty_respects_schema_qualified_targets() {
    use crate::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql = std::fs::read_to_string(idempotent_guard_fixture().join("uncertain.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let targets: Vec<_> = state
        .opaque_statements
        .iter()
        .map(|statement| {
            statement
                .target
                .as_ref()
                .map(|(schema, relation)| (schema.as_str(), relation.as_str()))
        })
        .collect();
    assert_eq!(
        targets,
        [
            Some(("public", "books")),
            Some(("public", "books")),
            Some(("public", "pending"))
        ]
    );
    assert!(state.relations[&("archive".into(), "books".into())]
        .coverage
        .all_proven());
    assert!(state.relations[&("public".into(), "readers".into())]
        .coverage
        .all_proven());

    let catalog =
        static_query_projection(&state, None, [("public".into(), "books".into())].into()).unwrap();
    assert!(catalog.bounded_relation("books").is_none());
    assert!(catalog.bounded_relation("archive.books").is_some());
    assert!(catalog.bounded_relation("public.books").is_none());
}

#[test]
fn postgres_idempotent_guard_withholds_unproven_unique_keys() {
    use crate::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql =
        std::fs::read_to_string(idempotent_guard_fixture().join("guard-bindings.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    for (schema, table) in [
        ("public", "ledger"),
        ("public", "journals"),
        ("public", "pamphlets"),
        ("annex", "pages"),
        ("public", "labels"),
    ] {
        let relation = state.relation(schema, table).unwrap();
        assert!(relation.unique_constraints.is_empty(), "{schema}.{table}");
        assert!(
            !relation.coverage.constraints.is_proven(),
            "{schema}.{table}"
        );
    }

    let addresses = state.relation("public", "addresses").unwrap();
    assert!(addresses.check_constraints.contains_key("email_not_null"));
    let meetings = state.relation("public", "meetings").unwrap();
    assert!(!meetings.coverage.constraints.is_proven());
    let volumes = state.relation("public", "volumes").unwrap();
    assert!(!volumes.coverage.partitions.is_proven());
    let scroll_items = state.relation("annex", "scroll_items").unwrap();
    assert!(!scroll_items.coverage.constraints.is_proven());
    let notes = state.relation("public", "notes").unwrap();
    assert!(notes.columns.iter().any(|column| column.name == "title"));

    let catalog = static_query_projection(
        &state,
        None,
        [("public".into(), "archived_notes".into())].into(),
    )
    .unwrap();
    assert!(catalog
        .unique_keys_for_scan("public.notes", false)
        .is_empty());
    assert_eq!(
        catalog.unique_keys_for_scan("public.notes", true),
        [vec![String::from("id")]]
    );
    assert_eq!(catalog.has_descendants("public.notes"), None);
}

#[test]
fn postgres_idempotent_guard_keeps_names_scoped_through_rename_and_drop() {
    use crate::catalog::supplement::static_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql =
        std::fs::read_to_string(idempotent_guard_fixture().join("conditional-names.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    for (schema, table) in [
        ("records_store", "records"),
        ("records_store", "staged_a"),
        ("records_store", "staged_b"),
        ("annex", "layout"),
    ] {
        let relation = state.relation(schema, table).unwrap();
        assert!(relation.unique_constraints.is_empty(), "{schema}.{table}");
        assert!(
            !relation.coverage.constraints.is_proven(),
            "{schema}.{table}"
        );
    }

    assert!(state
        .dropped_tables
        .contains_key(&("public".into(), "pending_a".into())));
    let drafts = state.relation("public", "drafts").unwrap();
    assert!(!drafts.coverage.columns.is_proven());

    let public = static_projection(&state, Some("public")).unwrap();
    assert_eq!(public.unique_keys("folios"), [vec![String::from("id")]]);
    assert_eq!(public.unique_keys("receipts"), [vec![String::from("id")]]);
    assert!(public.unique_keys("transcripts").is_empty());
    assert_eq!(
        public.unique_keys_for_scan("transcripts", true),
        [vec![String::from("id")]]
    );
    let annex = static_projection(&state, Some("annex")).unwrap();
    assert!(annex.unique_keys("folios").is_empty());
}

fn idempotent_guard_fixture() -> std::path::PathBuf {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    no_mistakes_invocation::RepoPath::parse(
        "test-cases/codebase-analysis/postgres-idempotent-guards/fixture",
    )
    .unwrap()
    .to_os_path(workspace)
}

#[test]
fn postgres_conditional_inheritance_tracks_candidate_parents_until_they_are_dropped() {
    use crate::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql =
        std::fs::read_to_string(idempotent_guard_fixture().join("review-inheritance.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let catalog = static_query_projection(&state, None, Default::default()).unwrap();
    for parent in [
        "public.first_parent",
        "public.fallback_parent",
        "archive.parent",
    ] {
        assert!(
            catalog.unique_keys_for_scan(parent, false).is_empty(),
            "{parent}"
        );
        assert_eq!(
            catalog.unique_keys_for_scan(parent, true),
            [vec![String::from("id")]]
        );
    }
    for table in [
        "public.replacement",
        "public.independent",
        "public.sequence_parent",
    ] {
        assert_eq!(
            catalog.unique_keys_for_scan(table, false),
            [vec![String::from("id")]]
        );
    }
}

#[test]
fn postgres_generated_names_only_suppress_guards_with_proven_allocation() {
    use crate::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

    let sql =
        std::fs::read_to_string(idempotent_guard_fixture().join("review-generated-occupancy.sql"))
            .unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    assert!(state
        .sequences
        .contains_key(&("public".into(), "events_id_seq1".into())));
    assert!(state.relation("public", "items").unwrap().indexes["items_id_key1"].proven);

    let catalog = static_query_projection(&state, None, Default::default()).unwrap();
    assert_eq!(
        catalog.unique_keys_for_scan("public.stable_parent", false),
        [vec![String::from("id")]]
    );
    for parent in ["public.sequence_parent", "public.index_parent"] {
        assert!(
            catalog.unique_keys_for_scan(parent, false).is_empty(),
            "{parent}"
        );
        assert_eq!(
            catalog.unique_keys_for_scan(parent, true),
            [vec![String::from("id")]],
            "{parent}"
        );
    }
}

#[test]
fn skipped_view_does_not_acquire_runtime_template_columns() {
    use crate::catalog::runtime_tables::{RuntimeTableDeclaration, RuntimeTablePatterns};
    use crate::catalog::supplement::static_query_projection;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/review-omitted-bounds.sql"));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("review-omitted-bounds.sql", &facts)]);
    let mut catalog = static_query_projection(
        &state,
        Some("public"),
        [("public".into(), "reader_view".into())].into(),
    )
    .unwrap();
    let patterns = RuntimeTablePatterns::compile(&[RuntimeTableDeclaration {
        pattern: "public[.](reader_view|runtime_reader)".into(),
        template: "readers".into(),
    }])
    .unwrap();
    catalog.bind_runtime_tables(&patterns);
    assert!(catalog.relation_columns("public.runtime_reader").is_some());
    assert!(catalog.relation_columns("public.reader_view").is_none());
}
