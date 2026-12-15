use std::path::PathBuf;

pub(super) fn replay_write_findings(catalog_json: Option<&str>, sql: &str) -> Vec<(usize, String)> {
    use crate::no_generated_column_writes::catalog;
    use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog};
    use no_mistakes_postgres_sql::extract_migration_facts;
    let mut migration = extract_migration_facts(sql);
    migration.path = PathBuf::from("migration.sql");
    let schema = [&migration];
    let parsed = catalog_json.map(|json| SchemaCatalog::from_json(json).unwrap());
    let baseline = parsed
        .as_ref()
        .map(|parsed| catalog::before_migrations(parsed, &schema).unwrap())
        .unwrap_or_default();
    let options = crate::no_generated_column_writes::Policy::default();
    let statement = extract_sql_statement_facts(sql);
    let snapshots = super::super::history::snapshots(
        &schema,
        &migration,
        std::slice::from_ref(&statement),
        &options,
        &baseline,
    );
    let mut findings = Vec::new();
    let uncertainty = super::super::positional::PositionalUncertainty::Report;
    let lookup = |line: usize, column: usize| {
        &snapshots[&super::super::history::snapshot_key(&migration, line, column)]
    };
    super::super::extend_writes(
        "migration.sql",
        &[statement],
        &mut |_, _, _, f| findings.push(f),
        &lookup,
        &super::super::positional::WriteScan {
            source: Some(sql),
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    findings
        .into_iter()
        .map(|f| (f.line, f.target.unwrap_or_default()))
        .collect()
}

#[test]
fn round2_view_lifecycle_and_quoted_column_retirement_regressions() {
    let renamed_view = replay_write_findings(
        Some(write_fixture!("renamed-view.json")),
        write_fixture!("renamed-view.sql"),
    );
    assert_eq!(renamed_view, vec![(2, "g".to_string())]);

    let replace_view = replay_write_findings(
        Some(write_fixture!("replace-view.json")),
        write_fixture!("replace-view.sql"),
    );
    assert!(replace_view.is_empty(), "{replace_view:?}");

    let same_line_view = replay_write_findings(None, write_fixture!("same-line-view.sql"));
    assert!(same_line_view.is_empty(), "{same_line_view:?}");

    let out_of_path_drop = replay_write_findings(
        Some(write_fixture!("out-of-path-drop.json")),
        write_fixture!("out-of-path-drop.sql"),
    );
    assert!(out_of_path_drop.is_empty(), "{out_of_path_drop:?}");

    let quoted_drop = replay_write_findings(None, write_fixture!("quoted-drop.sql"));
    assert_eq!(quoted_drop, vec![(5, "unanalyzable".to_string())]);

    let dynamic_alter = replay_write_findings(None, write_fixture!("dynamic-alter.sql"));
    assert_eq!(dynamic_alter, vec![(10, "g".to_string())]);

    let temp_shadow = replay_write_findings(None, write_fixture!("temp-shadow.sql"));
    assert!(temp_shadow.is_empty(), "{temp_shadow:?}");

    let temp_view_drop = replay_write_findings(None, write_fixture!("temp-view-drop.sql"));
    assert_eq!(temp_view_drop, vec![(5, "g".to_string())]);

    let missing_move = replay_write_findings(
        Some(write_fixture!("replace-view.json")),
        write_fixture!("missing-move.sql"),
    );
    assert!(missing_move.is_empty(), "{missing_move:?}");

    let dynamic_view_path = replay_write_findings(None, write_fixture!("dynamic-view-path.sql"));
    assert!(dynamic_view_path.is_empty(), "{dynamic_view_path:?}");

    let on_commit_drop_unresolved =
        replay_write_findings(None, write_fixture!("on-commit-drop-unresolved.sql"));
    assert_eq!(
        on_commit_drop_unresolved,
        vec![(9, "unanalyzable".to_string())]
    );

    let pre_existing_guarded_rename = replay_write_findings(
        Some(write_fixture!("pre-existing-guarded-rename.json")),
        write_fixture!("pre-existing-guarded-rename.sql"),
    );
    assert!(
        pre_existing_guarded_rename.is_empty(),
        "{pre_existing_guarded_rename:?}"
    );

    let pre_existing_guarded_schema = replay_write_findings(
        Some(write_fixture!("pre-existing-guarded-schema.json")),
        write_fixture!("pre-existing-guarded-schema.sql"),
    );
    assert!(
        pre_existing_guarded_schema.is_empty(),
        "{pre_existing_guarded_schema:?}"
    );

    let ordered_pg_temp_rename_public_first = replay_write_findings(
        Some(write_fixture!("ordered-pg-temp-rename-public-first.json")),
        write_fixture!("ordered-pg-temp-rename-public-first.sql"),
    );
    assert!(
        ordered_pg_temp_rename_public_first.is_empty(),
        "{ordered_pg_temp_rename_public_first:?}"
    );

    let ordered_pg_temp_first = replay_write_findings(
        Some(write_fixture!("ordered-pg-temp-rename-public-first.json")),
        write_fixture!("ordered-pg-temp-first.sql"),
    );
    assert_eq!(ordered_pg_temp_first, vec![(4, "g".to_string())]);

    let drop_then_replace_view = replay_write_findings(
        Some(write_fixture!("replace-view.json")),
        write_fixture!("drop-then-replace-view.sql"),
    );
    assert_eq!(drop_then_replace_view, vec![(2, "g".to_string())]);

    let sibling_subquery_set_config = replay_write_findings(
        Some(write_fixture!("sibling-subquery-set-config.json")),
        write_fixture!("sibling-subquery-set-config.sql"),
    );
    assert_eq!(
        sibling_subquery_set_config,
        vec![(3, "unanalyzable".to_string())]
    );
}
