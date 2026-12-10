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
