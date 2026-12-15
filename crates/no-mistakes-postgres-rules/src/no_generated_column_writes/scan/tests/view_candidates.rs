use super::view_lifecycle::replay_write_findings;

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
