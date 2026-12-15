use super::tests::live_cols;
#[test]
fn qualified_alter_identity_reaches_findings_and_verdicts() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/review-live-regressions.sql"));
    let schema = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let statements = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
    let live = live_cols(&[&schema]);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".to_string()]),
        ..Default::default()
    })
    .unwrap();
    let tracked = super::tracked_columns(&live, &opts);
    let columns = super::column_index(&live);
    for select in &statements.selects[statements.selects.len() - 2..] {
        let findings = super::super::column_findings(
            "fixture.sql",
            &select.column_uses,
            &opts,
            &tracked,
            &columns,
        );
        assert_eq!(findings.len(), 1, "{findings:#?}");
        assert!(findings[0].message.contains("qualified.g"));
    }
    let verdict = super::super::verdicts::judge("where", &statements, &tracked, &columns);
    assert_eq!(
        verdict.status,
        no_mistakes_postgres_engine::SqlVerdictStatus::Violation
    );
}

#[test]
fn same_line_drop_prevents_later_temporary_predicate_finding() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-generated-column-predicates/fixture/review-followups/sql/temp-session.sql"));
    let schema = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();
    let live = live_cols(&[&schema]);
    let tracked = super::tracked_columns(&live, &opts);
    let columns = super::column_index(&live);
    let mut cursor = super::TemporaryCursor::with_permanent(Default::default(), &schema, &opts);
    let uses: Vec<_> = facts
        .selects
        .iter()
        .flat_map(|s| &s.column_uses)
        .filter(|u| u.line == 6)
        .collect();
    assert_eq!(uses.len(), 2);
    let counts: Vec<_> = uses
        .iter()
        .map(|u| {
            cursor.advance_before((u.line, u.position_column));
            let active = cursor.active_catalog();
            super::super::ownership::column_checks_active(
                "temp-session.sql",
                std::slice::from_ref(*u),
                &opts,
                &tracked,
                &columns,
                active,
                None,
            )
            .findings
            .len()
        })
        .collect();
    assert_eq!(counts, [1, 0]);
}

#[test]
fn temporary_relations_clear_between_schema_files() {
    let file_a =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("temp-session.sql"));
    let file_b =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("permanent-session.sql"));
    let live = live_cols(&[&file_a, &file_b]);
    assert!(live["items"]["g"].is_generated);
}

#[test]
fn bare_extra_binds_to_unique_search_path_owner_and_leaves_ambiguous_names_unbound() {
    let unique =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("unique-owner.sql"));
    let live = live_cols(&[&unique]);
    let build_opts = |functions| {
        super::super::super::compile::compile_options(&super::super::super::Options {
            functions,
            extra_generated_columns: vec![super::super::super::ExtraGeneratedColumn {
                table: "items".into(),
                column: "g".into(),
                source_column: "id".into(),
            }],
            ..Default::default()
        })
        .unwrap()
    };
    let opts = build_opts(None);
    let tracked = super::tracked_columns(&live, &opts);
    assert_eq!(tracked[0].identity, "audit.items");

    let ambiguous =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("ambiguous-owner.sql"));
    let live_ambig = live_cols(&[&ambiguous]);
    assert_eq!(
        super::tracked_columns(&live_ambig, &opts)[0].identity,
        "items"
    );

    let qualified_public =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("shadowed-owner.sql"));
    let live_public = live_cols(&[&qualified_public]);
    let public_tracked = super::tracked_columns(&live_public, &opts);
    assert_eq!(public_tracked[0].identity, "items");
    assert_eq!(
        public_tracked[0].unique_owner.as_deref(),
        Some("public.items")
    );
    let public_cols = super::column_index(&live_public).with_external_relations(&public_tracked);
    let hit_counts = |sql: &str, opts, tracked, cols, sp| {
        no_mistakes_postgres_engine::extract_sql_statement_facts(sql)
            .selects
            .iter()
            .map(|s| {
                super::super::ownership::column_checks_active(
                    "q.sql",
                    &s.column_uses,
                    opts,
                    tracked,
                    cols,
                    None,
                    sp,
                )
                .findings
                .len()
            })
            .collect::<Vec<_>>()
    };
    let hits = hit_counts(
        predicate_sql!("shadowed-queries.sql"),
        &opts,
        &public_tracked,
        &public_cols,
        None,
    );
    assert_eq!(hits, [1, 1, 0]);
    let single_q = no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_sql!(
        "qualified-query.sql"
    ));
    assert_eq!(
        super::super::verdicts::judge("where", &single_q, &public_tracked, &public_cols).status,
        no_mistakes_postgres_engine::SqlVerdictStatus::Violation
    );

    let archive =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("generated-archive.sql"));
    let archive_live = live_cols(&[&archive]);
    let mixed_opts = build_opts(Some(vec!["lower".into()]));
    let archive_tracked = super::tracked_columns(&archive_live, &mixed_opts);
    assert!(archive_tracked
        .iter()
        .any(|item| item.identity == "items" && item.unique_owner.is_none()));
    let archive_cols = super::column_index(&archive_live).with_external_relations(&archive_tracked);
    let public_sp = no_mistakes_postgres_sql::types::SqlCreationNamespace::Single("public".into());
    assert_eq!(
        hit_counts(
            predicate_sql!("bare-query.sql"),
            &mixed_opts,
            &archive_tracked,
            &archive_cols,
            Some(&public_sp)
        ),
        [1]
    );
    let plain_archive =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("plain-archive.sql"));
    let plain_live = live_cols(&[&plain_archive]);
    assert_eq!(
        hit_counts(
            predicate_sql!("archive-query.sql"),
            &opts,
            &super::tracked_columns(&plain_live, &opts),
            &super::column_index(&plain_live),
            None
        ),
        [0]
    );

    let temp_only =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("temporary-extra.sql"));
    let mut cursor = super::TemporaryCursor::with_permanent(Default::default(), &temp_only, &opts);
    cursor.advance_before((usize::MAX, usize::MAX));
    let active = cursor.active_catalog().unwrap();
    assert!(active.0.iter().all(|item| item.identity == "items"));
}

#[test]
fn unqualified_drop_does_not_remove_qualified_schema_table_without_namespace() {
    let sql = predicate_sql!("unqualified-drop.sql");
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["audit.items"]["g"].is_generated);

    let qualified_drop = no_mistakes_postgres_sql::extract_migration_facts(&format!(
        "{sql}\nDROP TABLE IF EXISTS audit.items;"
    ));
    assert!(!live_cols(&[&qualified_drop]).contains_key("audit.items"));
}

#[test]
fn ordered_guarded_create_checks_first_schema_not_public_fallback() {
    let sql = predicate_sql!("ordered-guard.sql");
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["items"]["g"].is_generated);

    let qualified_existing =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("ambient-ordered.sql"));
    let qualified_live = live_cols(&[&qualified_existing]);
    assert!(!qualified_live.contains_key("public.items"));
    assert!(!qualified_live["items"]["g"].is_generated);

    let namesake =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("public-ordered.sql"));
    assert!(!live_cols(&[&namesake]).contains_key("items"));

    let skipped =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("audit-ordered.sql"));
    let skipped_live = live_cols(&[&skipped]);
    assert!(!skipped_live.contains_key("items"));

    let outside_path =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("archive-ordered.sql"));
    let outside_live = live_cols(&[&outside_path]);
    assert!(outside_live["items"]["g"].is_generated);
    let opts = super::super::super::compile::compile_options(&super::super::super::Options {
        functions: Some(vec!["lower".into()]),
        ..Default::default()
    })
    .unwrap();
    let tracked = super::tracked_columns(&outside_live, &opts);
    let columns = super::column_index(&outside_live);
    let q =
        no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_sql!("bare-query.sql"));
    let found = super::super::ownership::column_checks_active(
        "q.sql",
        &q.selects[0].column_uses,
        &opts,
        &tracked,
        &columns,
        None,
        None,
    );
    assert_eq!(found.findings.len(), 1);
}
