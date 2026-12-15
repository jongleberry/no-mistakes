use super::view_lifecycle::replay_write_findings;
use std::path::PathBuf;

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
    super::super::extend_writes(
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
