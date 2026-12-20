use super::*;
use crate::codebase::postgres::{EmbeddedSqlOptions, PostgresSchemaOptions};

fn root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-required-predicates/fixture/deferred"),
    )
}

#[test]
fn invalid_write_path_pattern_selects_no_files() {
    let root = root();
    let plan = CheckFactPlan {
        postgres_write_sql_include: vec!["[".into()],
        ..Default::default()
    };
    assert!(write_sql_paths(&root, &[root.join("sql/locations.sql")], &plan).is_empty());
}

#[test]
fn projections_are_prepared_once_and_borrowed_for_repeated_consumers() {
    let root = root();
    let sql = root.join("sql/locations.sql");
    let ts = root.join("queries.ts");
    let profiles = vec![EmbeddedSqlOptions::configured("@db", &[])];
    let sources = crate::codebase::rules::source_store_for_files(&[sql.clone(), ts.clone()]);
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            vec![sql.clone(), ts.clone()],
            Vec::new(),
            CheckFactPlan {
                postgres_schema: true,
                postgres_dml: true,
                postgres_sql_include: vec!["**/*.sql".into()],
                embedded_sql: true,
                embedded_sql_options: profiles.clone(),
                ..Default::default()
            },
            None,
            sources,
        );
    assert!(std::ptr::eq(
        facts.postgres_statements(&sql, None).unwrap(),
        facts.postgres_statements(&sql, None).unwrap()
    ));
    assert_eq!(
        facts.postgres_statements(&sql, None).unwrap()[0]
            .selects
            .len(),
        2
    );
    assert_eq!(
        facts
            .postgres_statements(&ts, Some(&profiles[0]))
            .unwrap()
            .len(),
        4
    );
    assert!(std::ptr::eq(
        facts.postgres_schema_file(&sql).unwrap(),
        facts.postgres_schema_file(&sql).unwrap()
    ));
    assert!(facts
        .postgres_schema_file(&root.join("missing.sql"))
        .unwrap_err()
        .to_string()
        .contains("prepared PostgreSQL facts are missing"));
    assert!(facts
        .postgres_statements(
            &ts,
            Some(&EmbeddedSqlOptions::configured("@example/db", &[]))
        )
        .is_err());
    let custom = crate::codebase::postgres::postgres_sql_paths(
        &root,
        &[sql],
        &PostgresSchemaOptions {
            sql_include: vec!["sql/*.sql".into()],
        },
    )
    .unwrap();
    assert_eq!(custom.len(), 1);
}

#[test]
fn request_preparation_preserves_io_failures_and_demand() {
    let root = root();
    let missing = root.join("absent.sql");
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&missing));
    let plan = CheckFactPlan {
        postgres_schema: true,
        postgres_dml: true,
        postgres_sql_include: vec!["**/*.sql".into()],
        ..Default::default()
    };
    let facts = prepare(
        &root,
        std::slice::from_ref(&missing),
        &sources,
        &plan,
        &CheckFactMap::default(),
    );
    assert!(facts
        .schema(&missing)
        .unwrap_err()
        .to_string()
        .contains("failed to collect PostgreSQL facts"));
    assert!(facts.statements(&missing, None).is_err());
    let empty = prepare(
        &root,
        &[missing],
        &sources,
        &CheckFactPlan::default(),
        &CheckFactMap::default(),
    );
    assert!(empty.schema.is_empty());
    assert!(empty.statements.is_empty());
}

#[test]
fn missing_embedded_projections_and_independent_sql_demands_are_recorded() {
    let root = root();
    let sql = root.join("sql/schema.sql");
    let ts = root.join("queries.ts");
    let sources = crate::codebase::rules::source_store_for_files(&[sql.clone(), ts.clone()]);
    let schema = prepare(
        &root,
        std::slice::from_ref(&sql),
        &sources,
        &CheckFactPlan {
            postgres_schema: true,
            postgres_sql_include: vec!["**/*.sql".into()],
            ..Default::default()
        },
        &CheckFactMap::default(),
    );
    assert_eq!(
        schema.schema(&sql).unwrap().tables[0].table_name,
        "snapshot"
    );
    assert!(schema.statements.is_empty());
    let dml = prepare(
        &root,
        &[sql.clone(), ts.clone()],
        &sources,
        &CheckFactPlan {
            postgres_dml: true,
            postgres_fragments: true,
            postgres_sql_include: vec!["**/*.sql".into()],
            embedded_sql_options: vec![EmbeddedSqlOptions::configured("@example/db", &[])],
            ..Default::default()
        },
        &CheckFactMap::default(),
    );
    assert!(dml.schema.is_empty());
    assert!(dml
        .fragments(&ts, &EmbeddedSqlOptions::configured("@example/db", &[]))
        .is_err());
    assert!(dml.statements(&sql, None).is_ok());
    assert!(dml
        .statements(
            &ts,
            Some(&EmbeddedSqlOptions::configured("@example/db", &[]))
        )
        .unwrap_err()
        .to_string()
        .contains("prepared facts are missing"));
}

#[test]
fn prepared_schema_decodes_invalid_utf8_and_keeps_keys_and_indexes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    let fk = root.join("postgres-fk-index/invalid-utf8/migrations/001.sql");
    let redundant = root.join("postgres-redundant-index/invalid-utf8/migrations/001.sql");
    let files = vec![fk.clone(), redundant.clone()];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts = prepare(
        &root,
        &files,
        &sources,
        &CheckFactPlan {
            postgres_schema: true,
            postgres_sql_include: vec!["**/*.sql".into()],
            ..Default::default()
        },
        &CheckFactMap::default(),
    );
    let fk_facts = facts.schema(&fk).unwrap();
    assert!(fk_facts.unanalyzable_statements.is_empty(), "{fk_facts:?}");
    assert!(fk_facts
        .foreign_keys
        .iter()
        .any(|key| { key.table_name == "comments" && key.column_names == ["post_id"] }));
    let index_facts = facts.schema(&redundant).unwrap();
    assert!(
        index_facts.unanalyzable_statements.is_empty(),
        "{index_facts:?}"
    );
    let names: Vec<_> = index_facts
        .indexes
        .iter()
        .filter_map(|index| index.name.as_deref())
        .collect();
    assert!(names.contains(&"idx_events__topic_id"), "{names:?}");
    assert!(
        names.contains(&"idx_events__topic_id__created_at"),
        "{names:?}"
    );
}

mod bound_demand;
mod variant_demand;

mod bind_column_uses;
mod copy_recovery;

mod conflict_functions;

mod conflict_location_demand;

mod scan_compatibility;

#[test]
fn explain_write_plans_share_sources_and_preserve_native_projection_scopes() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explain-write-rollback/fixture"),
    );
    let shared = root.join("example/benchmarks/update.sql");
    let explain_only = root.join("cases/benchmarks/suppressions.sql");
    let writes_only = root.join("cases/other/outside.sql");
    let unparsed = root.join("cases/benchmarks/unparsed.sql");
    let no_explain = root.join("cases/benchmarks/no-explain-do.sql");
    let missing = root.join("missing.sql");
    let files = [
        shared.clone(),
        explain_only.clone(),
        writes_only.clone(),
        unparsed.clone(),
        no_explain.clone(),
        missing.clone(),
    ];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts = prepare(
        &root,
        &files,
        &sources,
        &CheckFactPlan {
            postgres_schema: true,
            postgres_dml: true,
            postgres_sql_include: vec![
                "example/benchmarks/update.sql".into(),
                "cases/benchmarks/unparsed.sql".into(),
                "cases/benchmarks/no-explain-do.sql".into(),
            ],
            postgres_write_sql_include: vec!["cases/other/outside.sql".into()],
            postgres_explain_write_rollback_paths: Arc::new(
                [
                    shared.clone(),
                    explain_only.clone(),
                    unparsed.clone(),
                    no_explain.clone(),
                    missing.clone(),
                ]
                .into_iter()
                .collect(),
            ),
            ..Default::default()
        },
        &CheckFactMap::default(),
    );
    let plans = facts.explain_write_rollback(&shared).unwrap();
    assert_eq!(plans.writes.len(), 1);
    assert_eq!(plans.writes[0].kind, "UPDATE");
    assert_eq!(plans.writes[0].location.line, 1);
    assert!(plans.unanalyzable.is_empty());
    assert_eq!(facts.statements(&shared, None).unwrap().len(), 1);
    assert_eq!(facts.schema(&shared).unwrap().path, shared);

    assert_eq!(
        facts
            .explain_write_rollback(&explain_only)
            .unwrap()
            .writes
            .len(),
        3
    );
    assert!(facts.statements(&explain_only, None).is_err());
    assert!(facts.schema(&explain_only).is_err());
    assert_eq!(facts.statements(&writes_only, None).unwrap().len(), 1);
    assert!(facts.explain_write_rollback(&writes_only).is_err());

    assert!(facts.statements(&unparsed, None).unwrap()[0].parse_failed);
    let unparsed_plans = facts.explain_write_rollback(&unparsed).unwrap();
    assert!(unparsed_plans.writes.is_empty());
    assert_eq!(unparsed_plans.unanalyzable.len(), 1);
    assert!(facts.statements(&no_explain, None).unwrap()[0].parse_failed);
    let no_explain_plans = facts.explain_write_rollback(&no_explain).unwrap();
    assert!(no_explain_plans.writes.is_empty());
    assert!(no_explain_plans.unanalyzable.is_empty());
    assert_eq!(
        facts.explain_write_rollback[&missing]
            .as_ref()
            .unwrap_err()
            .source_kind,
        Some(std::io::ErrorKind::NotFound)
    );
    assert!(facts.explain_write_rollback(&missing).is_err());
    assert_eq!(sources.physical_read_count(), files.len());
}

mod explain_write_rollback;

#[test]
fn view_use_only_preparation_omits_incomplete_recovered_statements() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-use-recovery",
        ),
    );
    let sql = root.join("queries.sql");
    let source = std::fs::read_to_string(&sql).unwrap();
    let parsed = crate::codebase::postgres::parse::PreparedSql::new(&source);
    let recovered = crate::codebase::postgres::parse::parse_postgres_sql_lenient_with_sources(
        &source,
        parsed.normalized(),
    );
    assert!(recovered.iter().any(
        |item| !item.complete && matches!(item.statement, sqlparser::ast::Statement::Update(_))
    ));
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&sql));
    let prepared = prepare(
        &root,
        std::slice::from_ref(&sql),
        &sources,
        &CheckFactPlan {
            postgres_dml: true,
            postgres_view_uses: true,
            postgres_sql_include: vec!["**/*.sql".into()],
            ..Default::default()
        },
        &CheckFactMap::default(),
    );
    let [fact] = prepared.statements(&sql, None).unwrap() else {
        panic!("expected one prepared SQL file");
    };
    assert_eq!(
        fact.view_uses
            .iter()
            .map(|usage| usage.relation.as_str())
            .collect::<Vec<_>>(),
        ["notes", "complete_view"]
    );
}

#[test]
fn prepared_migrations_preserve_statement_local_compatibility_ddl() {
    use crate::codebase::postgres::parse::PreparedSql;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/prepared-projection-scope");
    let path = crate::codebase::ts_resolver::normalize_path(&root.join("sql/migration_compat.sql"));
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let sql = std::fs::read_to_string(&path).unwrap();
    let prepared = PreparedSql::new(&sql);
    let mut locations = Vec::new();
    let statements = prepared
        .parse_policy_with_locations(Some(&mut locations))
        .expect("exercise the successful prepared parse");
    let source_tokens =
        super::sql::statement_sources::for_schema(prepared.tokens(), &[], Some(&locations));
    assert_eq!(source_tokens.len(), statements.len());
    assert!(source_tokens.iter().all(|tokens| !tokens.is_empty()));
    assert!(
        source_tokens
            .iter()
            .map(|tokens| tokens.len())
            .sum::<usize>()
            <= prepared.tokens().len(),
        "statement token ranges must not index any source token twice"
    );

    let files = [path.clone()];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts = prepare(
        &root,
        &files,
        &sources,
        &CheckFactPlan {
            postgres_schema: true,
            postgres_sql_include: vec!["**/*.sql".into()],
            ..Default::default()
        },
        &CheckFactMap::default(),
    );
    let located = no_mistakes_postgres_sql::migration::extract_migration_facts(&sql);
    assert!(located.unanalyzable_statements.is_empty());
    let schema = facts.schema(&path).unwrap();
    assert_eq!(schema.schema_events, located.schema_events);
    assert!(schema.schema_events.iter().any(|event| {
        matches!(
            event.kind,
            no_mistakes_postgres_sql::SqlSchemaEventKind::AttachIndex(_)
        )
    }));
}

#[test]
fn fragment_demand_is_explicit_and_equal_text_shares_a_statement_projection() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-shape-policy/fixture/prepared"),
    );
    let file = root.join("src/builders.ts");
    let profile = EmbeddedSqlOptions::configured("@example/db", &[]);
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&file));
    let mut plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![profile.clone()],
        ..Default::default()
    };
    let without =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            vec![file.clone()],
            vec![],
            plan.clone(),
            None,
            Arc::clone(&sources),
        );
    assert!(without.postgres_fragments(&file, &profile).is_err());
    plan.include(CheckFactPlan {
        postgres_fragments: true,
        ..Default::default()
    });
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            vec![file.clone()],
            vec![],
            plan,
            None,
            sources,
        );
    let fragments = facts.postgres_fragments(&file, &profile).unwrap();
    assert_eq!(fragments.len(), 2);
    assert_ne!(fragments[0].line, fragments[1].line);
    assert!(Arc::ptr_eq(
        &fragments[0].statements,
        &fragments[1].statements
    ));
    assert!(std::ptr::eq(
        fragments,
        facts.postgres_fragments(&file, &profile).unwrap()
    ));
    assert!(facts.postgres_statements(&file, Some(&profile)).is_err());
    assert!(facts
        .postgres_fragments(&root.join("absent.ts"), &profile)
        .is_err());
}

#[test]
fn held_client_preserves_read_failure_after_inventory() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture/native-sqlx"),
    );
    let missing = root.join("src/disappeared.rs");
    let files = vec![root.join("src/lib.rs"), missing.clone()];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files,
            Vec::new(),
            CheckFactPlan {
                postgres_held: true,
                ..Default::default()
            },
            None,
            sources,
        );
    assert!(facts.postgres().held[&missing]
        .as_ref()
        .is_err_and(|error| error.contains("Could not read Rust source")));
}
