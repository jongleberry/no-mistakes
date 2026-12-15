use super::tests::live_cols;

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
fn unqualified_drop_does_not_remove_qualified_schema_table_without_namespace() {
    let sql = predicate_sql!("unqualified-drop.sql");
    let file = no_mistakes_postgres_sql::extract_migration_facts(sql);
    let live = live_cols(&[&file]);
    assert!(live["audit.items"]["g"].is_generated);

    let qualified_drop =
        no_mistakes_postgres_sql::extract_migration_facts(predicate_sql!("qualified-drop.sql"));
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
