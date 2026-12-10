use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
}

#[test]
fn postgres_supplement_offline_bounded_proves_immediate_primary_key_only() {
    let root = fixture();
    let ok = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("offline-bounded-pk.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    let ok_report: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(ok_report["rules"], serde_json::json!([]));

    let unbounded = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("offline-bounded-unbounded.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(unbounded.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&unbounded.stdout).unwrap();
    let targets: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["rule"] == "postgres-bounded-statements")
        .map(|row| row["target"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        targets,
        vec![
            "table:public.accounts".to_string(),
            "table:public.deferred_accounts".to_string()
        ]
    );
}

#[test]
fn postgres_migration_query_rules_run_without_a_catalog() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-migration-query-rules/fixture");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_migration_query_rules",
        &[("migration-only", root, PathBuf::new())],
        &[],
        &[],
    );
    let result = &report["migration-only"];
    assert_eq!(result["exitCode"], 1, "{result}");
    let checked = &result["report"];
    let rules = checked["rules"].as_array().unwrap();
    for rule in [
        "postgres-bounded-statements",
        "postgres-explicit-columns",
        "postgres-lock-ordering",
        "postgres-no-duplicate-keyed-lookups",
        "postgres-no-transformed-uuid-predicates",
        "postgres-redundant-index",
        "postgres-required-predicates",
    ] {
        assert!(
            rules.iter().any(|finding| finding["rule"] == rule),
            "{rule}: {checked}"
        );
    }
}

#[test]
fn postgres_migration_uuid_verdict_abstains_on_unobserved_expression_index() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-migration-query-rules/fixture");
    let args = [
        "--include-sql-verdicts",
        "--only",
        "postgres-no-transformed-uuid-predicates",
    ];
    for (effort, snapshot) in [
        ("max", "postgres_migration_uuid_verdict"),
        ("low", "postgres_migration_uuid_verdict_low"),
    ] {
        let report = super::check_json_snapshot::assert_saved_fixture_report(
            snapshot,
            &[("migration-only", root.clone(), PathBuf::new())],
            &[],
            &[args.as_slice(), &["--effort", effort]].concat(),
        );
        assert_eq!(report["migration-only"]["exitCode"], 1, "{report}");
        let checked = &report["migration-only"]["report"];
        let verdicts = checked["sqlVerdicts"].as_array().unwrap();
        assert_eq!(verdicts.len(), 2, "{checked}");
        assert!(
            verdicts.iter().all(|verdict| {
                verdict["status"] == "abstain"
                    && verdict["residualReasons"]
                        == serde_json::json!(["unobserved-expression-index-state"])
            }),
            "{checked}"
        );
    }
}

#[test]
fn postgres_idempotent_guard_keeps_unrelated_query_findings() {
    let root = idempotent_guard_fixture();
    super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_idempotent_guard_queries",
        &[
            ("matched", root.clone(), PathBuf::new()),
            ("mismatched", root.clone(), root.join("conditional.yml")),
            (
                "multiple-actions",
                root.clone(),
                root.join("multi-action.yml"),
            ),
        ],
        &[],
        &[],
    );
}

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
fn postgres_idempotent_guard_uncertainty_respects_schema_qualified_targets() {
    use no_mistakes_postgres_engine::catalog::supplement::static_query_projection;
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

#[test]
fn postgres_idempotent_guard_withholds_unproven_unique_keys() {
    use no_mistakes_postgres_engine::catalog::supplement::static_query_projection;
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
fn postgres_idempotent_guard_keeps_catalog_fallback_for_unscoped_gaps() {
    let root = idempotent_guard_fixture();
    let cases = [
        "untracked-layout",
        "unknown-target",
        "observed-fallback",
        "uncertain",
    ]
    .map(|case| (case, root.clone(), root.join(format!("{case}.yml"))));
    super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_idempotent_guard_catalog_fallback",
        &cases,
        &[],
        &[],
    );
}

#[test]
fn postgres_idempotent_guard_keeps_names_scoped_through_rename_and_drop() {
    use no_mistakes_postgres_engine::catalog::supplement::static_projection;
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

fn idempotent_guard_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture")
}
