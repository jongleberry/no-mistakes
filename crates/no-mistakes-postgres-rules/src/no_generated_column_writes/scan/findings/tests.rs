use std::path::PathBuf;

fn replay_write_findings(catalog_json: Option<&str>, sql: &str) -> Vec<(usize, String)> {
    use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog};
    use no_mistakes_postgres_sql::extract_migration_facts;
    let mut migration = extract_migration_facts(sql);
    migration.path = PathBuf::from("migration.sql");
    let schema = [&migration];
    let parsed = catalog_json.map(|json| SchemaCatalog::from_json(json).unwrap());
    let options = crate::no_generated_column_writes::Policy::default();
    let evaluation =
        super::super::Evaluation::prepare(&schema, parsed.as_ref(), &options, |_, _, _, _, _| {
            panic!("no configured columns")
        })
        .unwrap();
    let statement = extract_sql_statement_facts(sql);
    let snapshots = evaluation.lookup(&migration.path, std::slice::from_ref(&statement));
    let mut findings = Vec::new();
    let uncertainty = super::super::positional::PositionalUncertainty::Report;
    let lookup = |line, column| snapshots.at(line, column);
    super::extend_writes(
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

#[test]
fn round7_temp_incarnations_view_rewinds_and_same_line_drops() {
    let do_exec_drop = replay_write_findings(
        Some(write_fixture!("do-exec-drop.json")),
        write_fixture!("do-exec-drop.sql"),
    );
    assert_eq!(do_exec_drop, vec![(6, "g".to_string())]);

    let ordered_shadow_drop_absent =
        replay_write_findings(None, write_fixture!("ordered-shadow-drop-absent.sql"));
    assert_eq!(ordered_shadow_drop_absent, vec![(7, "g".to_string())]);

    let ordered_shadow_drop_present = replay_write_findings(
        Some(write_fixture!("ordered-shadow-drop-present.json")),
        write_fixture!("ordered-shadow-drop-absent.sql"),
    );
    assert!(
        ordered_shadow_drop_present.is_empty(),
        "{ordered_shadow_drop_present:?}"
    );

    let do_commit_recreate = replay_write_findings(None, write_fixture!("do-commit-recreate.sql"));
    assert_eq!(do_commit_recreate, vec![(6, "g".to_string())]);

    let guarded_rename_after_drop = replay_write_findings(
        Some(write_fixture!("guarded-rename-after-drop.json")),
        write_fixture!("guarded-rename-after-drop.sql"),
    );
    assert_eq!(guarded_rename_after_drop, vec![(2, "g".to_string())]);

    let guarded_schema_after_drop = replay_write_findings(
        Some(write_fixture!("guarded-schema-after-drop.json")),
        write_fixture!("guarded-schema-after-drop.sql"),
    );
    assert_eq!(guarded_schema_after_drop, vec![(2, "g".to_string())]);

    let ordered_view_collision = replay_write_findings(
        Some(write_fixture!("ordered-view-collision.json")),
        write_fixture!("ordered-view-collision.sql"),
    );
    assert_eq!(ordered_view_collision, vec![(3, "g".to_string())]);

    let ordered_bare_drop_collision = replay_write_findings(
        Some(write_fixture!("ordered-view-collision.json")),
        write_fixture!("ordered-bare-drop-collision.sql"),
    );
    assert_eq!(ordered_bare_drop_collision, vec![(3, "g".to_string())]);

    let ambiguous_view_collision = replay_write_findings(
        Some(write_fixture!("ordered-view-collision.json")),
        write_fixture!("ambiguous-view-collision.sql"),
    );
    assert_eq!(
        ambiguous_view_collision,
        vec![(3, "unanalyzable".to_string())]
    );

    let same_line_drop_view = replay_write_findings(
        Some(write_fixture!("renamed-view.json")),
        write_fixture!("same-line-drop-view.sql"),
    );
    assert_eq!(same_line_drop_view, vec![(1, "g".to_string())]);
}

#[test]
fn round8_view_rewinds_unresolved_add_retirements_and_scoped_views() {
    let guarded_rename_after_bare_drop = replay_write_findings(
        Some(write_fixture!("pre-existing-guarded-rename.json")),
        write_fixture!("guarded-rename-after-bare-drop.sql"),
    );
    assert_eq!(guarded_rename_after_bare_drop, vec![(3, "g".to_string())]);

    let ordered_create_drop_view =
        replay_write_findings(None, write_fixture!("ordered-create-drop-view.sql"));
    assert_eq!(ordered_create_drop_view, vec![(5, "g".to_string())]);

    let ordered_drop_baseline_view = replay_write_findings(
        Some(write_fixture!("ordered-drop-baseline-view.json")),
        write_fixture!("ordered-drop-baseline-view.sql"),
    );
    assert!(
        ordered_drop_baseline_view.is_empty(),
        "{ordered_drop_baseline_view:?}"
    );

    let settled_ordinary_add = replay_write_findings(
        Some(write_fixture!("settled-ordinary-add.json")),
        write_fixture!("settled-ordinary-add.sql"),
    );
    assert!(settled_ordinary_add.is_empty(), "{settled_ordinary_add:?}");

    let guarded_add_keeps_uncertainty = replay_write_findings(
        Some(write_fixture!("settled-ordinary-add.json")),
        write_fixture!("guarded-add-keeps-uncertainty.sql"),
    );
    assert_eq!(
        guarded_add_keeps_uncertainty,
        vec![(4, "unanalyzable".to_string())]
    );

    let updatable_view_shadows_table = replay_write_findings(
        Some(write_fixture!("updatable-view-shadows-table.json")),
        write_fixture!("updatable-view-shadows-table.sql"),
    );
    assert_eq!(updatable_view_shadows_table, vec![(3, "g".to_string())]);

    use no_mistakes_postgres_engine::extract_sql_statement_facts;
    use no_mistakes_postgres_sql::extract_migration_facts;

    let mut f1 = extract_migration_facts(write_fixture!(
        "round8-view-rewinds-unresolved-add-retirements-an.sql"
    ));
    f1.path = PathBuf::from("001.sql");
    let sql2 = write_fixture!("round8-view-rewinds-unresolved-add-retirements-an-2.sql");
    let mut f2 = extract_migration_facts(sql2);
    f2.path = PathBuf::from("002.sql");
    let schema = [&f1, &f2];
    let opts = crate::no_generated_column_writes::Policy::default();
    let stmt2 = extract_sql_statement_facts(sql2);
    let baseline = super::super::super::catalog::LiveTables::default();
    let snaps = super::super::history::snapshots(
        &schema,
        &f2,
        std::slice::from_ref(&stmt2),
        &opts,
        &baseline,
    );
    let mut findings = Vec::new();
    let uncertainty = super::super::positional::PositionalUncertainty::Report;
    let lookup = |line: usize, column: usize| {
        &snaps[&super::super::history::snapshot_key(&f2, line, column)]
    };
    super::extend_writes(
        "002.sql",
        &[stmt2],
        &mut |_, _, _, f| findings.push(f),
        &lookup,
        &super::super::positional::WriteScan {
            source: Some(sql2),
            anchors: &[],
            uncertainty: &uncertainty,
        },
    );
    let cross_file_temps: Vec<_> = findings
        .into_iter()
        .map(|f| (f.line, f.target.unwrap_or_default()))
        .collect();
    assert_eq!(cross_file_temps, vec![(4, "g".to_string())]);
}

#[test]
fn round9_view_candidates_and_do_rollback_snapshots() {
    let surviving_view = replay_write_findings(None, write_fixture!("surviving-view.sql"));
    assert_eq!(surviving_view, vec![(5, "unanalyzable".to_string())]);

    let renamed_candidates = replay_write_findings(None, write_fixture!("renamed-candidates.sql"));
    assert_eq!(renamed_candidates, vec![(5, "g".to_string())]);

    let do_rollback_writes = replay_write_findings(None, write_fixture!("do-rollback-writes.sql"));
    assert_eq!(do_rollback_writes, vec![(9, "g".to_string())]);

    let coderabbit_same_name =
        replay_write_findings(None, write_fixture!("coderabbit-same-name.sql"));
    assert_eq!(coderabbit_same_name, vec![(6, "g".to_string())]);

    let audit_stays_protected =
        replay_write_findings(None, write_fixture!("audit-stays-protected.sql"));
    assert!(
        audit_stays_protected.is_empty(),
        "{audit_stays_protected:?}"
    );

    let replace_same_name = replay_write_findings(None, write_fixture!("replace-same-name.sql"));
    assert_eq!(replace_same_name, vec![(6, "g".to_string())]);

    let three_schema_same_name =
        replay_write_findings(None, write_fixture!("three-schema-same-name.sql"));
    assert_eq!(three_schema_same_name, vec![(6, "g".to_string())]);

    let quoted_schema_drop = replay_write_findings(None, write_fixture!("quoted-schema-drop.sql"));
    assert_eq!(quoted_schema_drop, vec![(5, "g".to_string())]);

    let temp_seeded_view = replay_write_findings(None, write_fixture!("temp-seeded-view.sql"));
    assert_eq!(temp_seeded_view, vec![(5, "g".to_string())]);

    let temp_uncertain_view =
        replay_write_findings(None, write_fixture!("temp-uncertain-view.sql"));
    assert_eq!(temp_uncertain_view, vec![(4, "unanalyzable".to_string())]);
}

#[test]
fn round12_pg_temp_ordered_view_baseline_precedence_and_discard() {
    let baseline_json = Some(write_fixture!("replace-view.json"));
    let temp_first_preserves_baseline = replay_write_findings(
        baseline_json,
        write_fixture!("temp-first-preserves-baseline.sql"),
    );
    assert!(
        temp_first_preserves_baseline.is_empty(),
        "{temp_first_preserves_baseline:?}"
    );

    let temp_first_after_drop_preserves_baseline = replay_write_findings(
        baseline_json,
        write_fixture!("temp-first-after-drop-preserves-baseline.sql"),
    );
    assert!(
        temp_first_after_drop_preserves_baseline.is_empty(),
        "{temp_first_after_drop_preserves_baseline:?}"
    );

    let later_temp_does_not_obscure_public_view = replay_write_findings(
        None,
        write_fixture!("later-temp-does-not-obscure-public-view.sql"),
    );
    assert!(
        later_temp_does_not_obscure_public_view.is_empty(),
        "{later_temp_does_not_obscure_public_view:?}"
    );

    let discard_temp_unshadows_table =
        replay_write_findings(None, write_fixture!("discard-temp-unshadows-table.sql"));
    assert_eq!(discard_temp_unshadows_table, vec![(6, "g".to_string())]);

    let discard_all_unshadows_table =
        replay_write_findings(None, write_fixture!("discard-all-unshadows-table.sql"));
    assert_eq!(discard_all_unshadows_table, vec![(6, "g".to_string())]);

    let temp_dep_qualified = replay_write_findings(None, write_fixture!("temp-dep-qualified.sql"));
    assert_eq!(temp_dep_qualified, vec![(5, "g".to_string())]);

    let temp_dep_unqualified_ordered =
        replay_write_findings(None, write_fixture!("temp-dep-unqualified-ordered.sql"));
    assert_eq!(
        temp_dep_unqualified_ordered,
        vec![(5, "unanalyzable".to_string())]
    );

    let temp_dep_unqualified_ambient =
        replay_write_findings(None, write_fixture!("temp-dep-unqualified-ambient.sql"));
    assert_eq!(temp_dep_unqualified_ambient, vec![(5, "g".to_string())]);

    let temp_dep_preserves_baseline =
        replay_write_findings(baseline_json, write_fixture!("temp-dep-qualified.sql"));
    assert!(
        temp_dep_preserves_baseline.is_empty(),
        "{temp_dep_preserves_baseline:?}"
    );

    let merged_view_candidates =
        replay_write_findings(None, write_fixture!("merged-view-candidates.sql"));
    assert_eq!(
        merged_view_candidates,
        vec![(7, "unanalyzable".to_string())]
    );

    let replace_baseline_json = Some(write_fixture!("replace-baseline-json.json"));
    let replace_uses_baseline_source = replay_write_findings(
        replace_baseline_json,
        write_fixture!("replace-uses-baseline-source.sql"),
    );
    assert!(
        replace_uses_baseline_source.is_empty(),
        "{replace_uses_baseline_source:?}"
    );
}
