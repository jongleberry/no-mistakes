#[path = "cli_postgres_snapshot_required_predicates.rs"]
mod cli_postgres_snapshot_required_predicates;
#[path = "cli_postgres_snapshot_sql_shape_policy.rs"]
mod cli_postgres_snapshot_sql_shape_policy;
#[path = "cli_postgres_snapshot_sql_shape_policy_bounded.rs"]
mod cli_postgres_snapshot_sql_shape_policy_bounded;
#[path = "cli_postgres_snapshot_sql_shape_policy_opt_in.rs"]
mod cli_postgres_snapshot_sql_shape_policy_opt_in;
#[path = "cli_postgres_snapshot_sql_shape_policy_returns.rs"]
mod cli_postgres_snapshot_sql_shape_policy_returns;
#[path = "cli_postgres_snapshot_sql_statement_policy.rs"]
mod cli_postgres_snapshot_sql_statement_policy;
#[path = "cli_postgres_snapshot_sql_statement_policy_txn.rs"]
mod cli_postgres_snapshot_sql_statement_policy_txn;
#[path = "cli_postgres_snapshot_status_lifecycle.rs"]
mod cli_postgres_snapshot_status_lifecycle;
#[path = "cli_postgres_snapshot_table_shape.rs"]
mod cli_postgres_snapshot_table_shape;
#[path = "cli_postgres_snapshot_transformed_uuid_predicates.rs"]
mod cli_postgres_snapshot_transformed_uuid_predicates;
#[path = "cli_postgres_snapshot_unanalyzable_schema.rs"]
mod cli_postgres_snapshot_unanalyzable_schema;
#[path = "cli_postgres_snapshot_undeclared_executors.rs"]
mod cli_postgres_snapshot_undeclared_executors;
#[path = "cli_postgres_snapshot_unmatched_executors.rs"]
mod cli_postgres_snapshot_unmatched_executors;
#[path = "cli_postgres_snapshot_value_const_holes.rs"]
mod cli_postgres_snapshot_value_const_holes;

#[path = "cli_check_rules_postgres_json_relation_ids.rs"]
mod cli_check_rules_postgres_json_relation_ids;

#[path = "cli_check_postgres_statement_lines.rs"]
mod cli_check_postgres_statement_lines;

#[path = "cli_check_postgres_body_recovery.rs"]
mod cli_check_postgres_body_recovery;

#[path = "cli_check_postgres_release_blocker.rs"]
mod cli_check_postgres_release_blocker;

#[path = "cli_check_rules_postgres.rs"]
mod cli_check_rules_postgres;
#[path = "cli_check_rules_postgres_add_column.rs"]
mod cli_check_rules_postgres_add_column;
#[path = "cli_check_rules_postgres_annotation.rs"]
mod cli_check_rules_postgres_annotation;
#[path = "cli_check_rules_postgres_array.rs"]
mod cli_check_rules_postgres_array;
#[path = "cli_check_rules_postgres_bounded.rs"]
mod cli_check_rules_postgres_bounded;
#[path = "cli_check_rules_postgres_column_naming.rs"]
mod cli_check_rules_postgres_column_naming;
#[path = "cli_check_rules_postgres_column_trigger.rs"]
mod cli_check_rules_postgres_column_trigger;
#[path = "cli_check_rules_postgres_conflict.rs"]
mod cli_check_rules_postgres_conflict;
#[path = "cli_check_rules_postgres_ddl_unanalyzable.rs"]
mod cli_check_rules_postgres_ddl_unanalyzable;
#[path = "cli_check_rules_postgres_dml.rs"]
mod cli_check_rules_postgres_dml;
#[path = "cli_check_rules_postgres_duplicate_function.rs"]
mod cli_check_rules_postgres_duplicate_function;
#[path = "cli_check_rules_postgres_finite_text.rs"]
mod cli_check_rules_postgres_finite_text;
#[path = "cli_check_rules_postgres_generated.rs"]
mod cli_check_rules_postgres_generated;
#[path = "cli_check_rules_postgres_helper_flow.rs"]
mod cli_check_rules_postgres_helper_flow;
#[path = "cli_check_rules_postgres_identifier_length.rs"]
mod cli_check_rules_postgres_identifier_length;
#[path = "cli_check_rules_postgres_imported_helpers.rs"]
mod cli_check_rules_postgres_imported_helpers;
#[path = "cli_check_rules_postgres_key_column_types.rs"]
mod cli_check_rules_postgres_key_column_types;
#[path = "cli_check_rules_postgres_migrations.rs"]
mod cli_check_rules_postgres_migrations;
#[path = "cli_check_rules_postgres_named_constraints.rs"]
mod cli_check_rules_postgres_named_constraints;
#[path = "cli_check_rules_postgres_object_naming.rs"]
mod cli_check_rules_postgres_object_naming;
#[path = "cli_check_rules_postgres_offset.rs"]
mod cli_check_rules_postgres_offset;
#[path = "cli_check_rules_postgres_regress_sql.rs"]
mod cli_check_rules_postgres_regress_sql;
#[path = "cli_check_rules_postgres_required_comments.rs"]
mod cli_check_rules_postgres_required_comments;
#[path = "cli_check_rules_postgres_sql_cross_file.rs"]
mod cli_check_rules_postgres_sql_cross_file;
#[path = "cli_check_rules_postgres_sql_shape_functions.rs"]
mod cli_check_rules_postgres_sql_shape_functions;
#[path = "cli_check_rules_postgres_sql_statement_policy.rs"]
mod cli_check_rules_postgres_sql_statement_policy;
#[path = "cli_check_rules_postgres_status_lifecycle.rs"]
mod cli_check_rules_postgres_status_lifecycle;
#[path = "cli_check_rules_postgres_table_shape.rs"]
mod cli_check_rules_postgres_table_shape;
#[path = "cli_check_rules_postgres_unmatched_executors.rs"]
mod cli_check_rules_postgres_unmatched_executors;
#[path = "cli_check_rules_postgres_variants.rs"]
mod cli_check_rules_postgres_variants;
#[path = "cli_postgres_catalog.rs"]
mod cli_postgres_catalog;
#[path = "cli_postgres_configured_helper_provenance.rs"]
mod cli_postgres_configured_helper_provenance;
#[path = "cli_postgres_fragment_regressions.rs"]
mod cli_postgres_fragment_regressions;
#[path = "cli_postgres_sql_verdicts.rs"]
mod cli_postgres_sql_verdicts;
#[path = "executed_postgres_boolean_api.rs"]
mod executed_postgres_boolean_api;
#[path = "executed_postgres_branch_regressions_api.rs"]
mod executed_postgres_branch_regressions_api;
#[path = "executed_postgres_control_flow_api.rs"]
mod executed_postgres_control_flow_api;
#[path = "executed_postgres_intrinsics_api.rs"]
mod executed_postgres_intrinsics_api;
#[path = "executed_postgres_returned_entrypoints_api.rs"]
mod executed_postgres_returned_entrypoints_api;
#[path = "executed_postgres_source_api.rs"]
mod executed_postgres_source_api;
#[path = "postgres_catalog_real/main.rs"]
mod postgres_catalog_real;

#[path = "cli_check_rules_postgres_test_state.rs"]
mod cli_check_rules_postgres_test_state;
#[path = "cli_check_sql_policy_effort.rs"]
mod cli_check_sql_policy_effort;

#[path = "cli_postgres_snapshot_declared_functions.rs"]
mod cli_postgres_snapshot_declared_functions;
#[path = "cli_postgres_snapshot_executor_recall.rs"]
mod cli_postgres_snapshot_executor_recall;
#[path = "cli_postgres_snapshot_function_locations.rs"]
mod cli_postgres_snapshot_function_locations;

#[path = "cli_postgres_snapshot_join_roots.rs"]
mod cli_postgres_snapshot_join_roots;
#[path = "cli_postgres_snapshot_native_advice.rs"]
mod cli_postgres_snapshot_native_advice;
#[path = "cli_postgres_snapshot_root_proofs.rs"]
mod cli_postgres_snapshot_root_proofs;

#[path = "cli_postgres_executor_names.rs"]
mod cli_postgres_executor_names;
#[path = "cli_postgres_snapshot_fixedpoint.rs"]
mod cli_postgres_snapshot_fixedpoint;

#[path = "cli_postgres_snapshot_empty_before_prefix_source.rs"]
mod cli_postgres_snapshot_empty_before_prefix_source;
#[path = "cli_postgres_snapshot_factory_alias_rejections.rs"]
mod cli_postgres_snapshot_factory_alias_rejections;
#[path = "cli_postgres_snapshot_identifier_aliased_guards.rs"]
mod cli_postgres_snapshot_identifier_aliased_guards;
#[path = "cli_postgres_snapshot_imported_builders.rs"]
mod cli_postgres_snapshot_imported_builders;
#[path = "cli_postgres_snapshot_lock_written_rows.rs"]
mod cli_postgres_snapshot_lock_written_rows;
#[path = "cli_postgres_snapshot_low_executor_shapes.rs"]
mod cli_postgres_snapshot_low_executor_shapes;

#[path = "cli_postgres_snapshot_identifier_compositions.rs"]
mod cli_postgres_snapshot_identifier_compositions;

#[path = "cli_postgres_snapshot_four_joined_lock_aliases.rs"]
mod cli_postgres_snapshot_four_joined_lock_aliases;

#[path = "cli_postgres_transformed_sites.rs"]
mod cli_postgres_transformed_sites;

#[path = "cli_postgres_site_identity.rs"]
mod cli_postgres_site_identity;

#[path = "cli_postgres_snapshot_grouping_recall.rs"]
mod cli_postgres_snapshot_grouping_recall;
#[path = "cli_postgres_snapshot_grouping_review.rs"]
mod cli_postgres_snapshot_grouping_review;

#[path = "cli_postgres_snapshot_grouping_parameter_collision.rs"]
mod cli_postgres_snapshot_grouping_parameter_collision;
#[path = "cli_postgres_snapshot_grouping_recovery.rs"]
mod cli_postgres_snapshot_grouping_recovery;

#[path = "cli_postgres_snapshot_grouping_coverage.rs"]
mod cli_postgres_snapshot_grouping_coverage;

#[path = "cli_postgres_snapshot_issue_3426_regressions.rs"]
mod cli_postgres_snapshot_issue_3426_regressions;

#[path = "cli_postgres_snapshot_issue_3426_transaction.rs"]
mod cli_postgres_snapshot_issue_3426_transaction;

#[test]
fn routine_locks_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/routine-locks");
    check_json_snapshot::assert_saved_fixture(
        "routine_locks",
        &[
            ("e-quoted", root.clone(), root.join("e-quoted.yml")),
            ("explain", root.clone(), root.join("explain.yml")),
            (
                "non-query-for",
                root.clone(),
                root.join("non-query-for.yml"),
            ),
        ],
    );
}

#[test]
fn routine_locks_e_quoted_reason_counts_match_decoded_lines() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/routine-locks");
    let report = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root,
            config: Some(std::path::PathBuf::from("e-quoted.yml")),
            write_baseline: false,
        },
    )
    .unwrap();
    assert_eq!(report.sites.len(), 3);
    assert_eq!(report.reason_counts.get("ux").copied(), Some(1));
    assert_eq!(report.reason_counts.len(), 1);
    assert_eq!(report.unmarked.len(), 2);
    let categories: Vec<_> = report
        .sites
        .iter()
        .map(|site| (site.category.as_str(), site.reason_category.as_deref()))
        .collect();
    assert_eq!(
        categories,
        vec![
            ("for-share", None),
            ("for-share", Some("ux")),
            ("for-update", None),
        ]
    );
}

#[test]
fn routine_locks_prefix_fingerprint_stays_stable_when_null_inserted() {
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/routine-locks");
    let before = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: base.join("prefix-before"),
            config: Some(std::path::PathBuf::from(".no-mistakes.yml")),
            write_baseline: false,
        },
    )
    .unwrap();
    let after = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: base.join("prefix-after"),
            config: Some(std::path::PathBuf::from(".no-mistakes.yml")),
            write_baseline: false,
        },
    )
    .unwrap();
    assert_eq!(before.sites.len(), 1);
    assert_eq!(after.sites.len(), 1);
    assert_eq!(before.sites[0].key, after.sites[0].key);
    assert_eq!(before.sites[0].line, 3);
    assert_eq!(after.sites[0].line, 4);
}

#[test]
fn routine_locks_baseline_init_refuses_unscoped_parse_failure_with_do_block() {
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/routine-locks/baseline-unscoped");
    let unscoped = saved_fixture::materialize_path(&source);
    let err = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: unscoped.path().to_path_buf(),
            config: Some(std::path::PathBuf::from("unscoped.yml")),
            write_baseline: true,
        },
    )
    .unwrap_err();
    assert!(
        err.to_string().contains(
            "cannot rewrite lock inventory baseline while selected files could not be analyzed"
        ),
        "unexpected error: {err:#}"
    );

    let procedural = saved_fixture::materialize_path(&source);
    let ok = no_mistakes::postgres_lock_inventory::run(
        &no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: procedural.path().to_path_buf(),
            config: Some(std::path::PathBuf::from("procedural-only.yml")),
            write_baseline: true,
        },
    )
    .unwrap();
    assert!(ok.baseline_updated);
    assert!(ok.failed_scans.is_empty());
}

#[test]
fn module_timing_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/module-timing");
    check_json_snapshot::assert_saved_fixture(
        "module_timing",
        &[("timing", root.clone(), root.join("timing.yml"))],
    );
}

#[test]
fn postgres_issue_8249_check_json_snapshot() {
    let root =
        check_json_snapshot::rules_path("postgres-sql-statement-policy", "issue-8249", "fixture");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "postgres_issue_8249",
        &[("join", root.clone(), root.join("config.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_union_loop_check_json_snapshot() {
    let rule = "postgres-lock-ordering";
    let config = check_json_snapshot::rules_path(rule, "configs", "union-loop.yml");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "postgres_union_loop",
        &[
            (
                "ordered",
                check_json_snapshot::rules_path(rule, "fixture", "union-loop"),
                config.clone(),
            ),
            (
                "unsafe",
                check_json_snapshot::rules_path(rule, "fixture", "union-unsafe"),
                config,
            ),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_union_loop_preserves_row_pairs_and_order() {
    use no_mistakes::codebase::postgres::{
        extract_executed_postgres_sql, EmbeddedSqlOptions, ExecutedPostgresSource,
    };

    let file = check_json_snapshot::rules_path("postgres-lock-ordering", "fixture", "union-loop")
        .join("probe.mts");
    let sources = [ExecutedPostgresSource {
        file_name: file.to_string_lossy().into_owned(),
        source: std::fs::read_to_string(file).unwrap(),
    }];
    let statements = extract_executed_postgres_sql(
        &sources,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    assert_eq!(statements.len(), 1);
    assert_eq!(statements[0].incomplete_reason, None);
    assert_eq!(
        statements[0].sql_text.as_deref(),
        Some(concat!(
            "WITH outcomes AS (SELECT r.id FROM tiles r JOIN tile_marks v ON v.rid = r.id ",
            "UNION ALL SELECT r.id FROM rings r JOIN ring_marks v ON v.rid = r.id) ",
            "SELECT * FROM outcomes"
        ))
    );
}

#[test]
fn const_array_sql_expansion_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/const-array-sql-expansion");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "const_array_sql_expansion",
        &[
            ("cases", root.clone(), root.join("no-mistakes.yml")),
            (
                "recovery_proof",
                root.clone(),
                root.join("recovery-proof.yml"),
            ),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
    let report = &reports["cases"]["report"];
    let rules = report["rules"].as_array().unwrap();
    let verdicts = report["sqlVerdicts"].as_array().unwrap();
    // A constant's own newlines do not move the finding off its hole.
    let proof = &reports["recovery_proof"]["report"];
    let recovery = proof["rules"].as_array().unwrap();
    for line in [29, 54] {
        assert!(recovery.iter().any(|f| f["line"] == line), "{recovery:?}");
    }
    for clean in [
        "src/property-keys-clean.mts",
        "src/template-expansion-clean.mts",
        "src/review-soundness-clean.mts",
    ] {
        assert!(
            !rules.iter().any(|f| f["file"] == clean),
            "clean fixture {clean} had rule findings: {rules:?}"
        );
        let file_verdicts: Vec<_> = verdicts.iter().filter(|v| v["file"] == clean).collect();
        assert!(!file_verdicts.is_empty(), "no verdicts for {clean}");
        for v in file_verdicts {
            assert_eq!(v["status"], "proven-clear", "{clean}: {v:?}");
            assert!(
                v["evidence"] == "exhaustive-union" || v["evidence"] == "exact",
                "{clean}: {v:?}"
            );
        }
    }
    for abstain in [
        "src/property-keys-abstain.mts",
        "src/template-expansion-abstain.mts",
        "src/review-soundness-abstain.mts",
    ] {
        let affected = |rule: &str| {
            rules
                .iter()
                .filter(|f| {
                    f["file"] == abstain
                        && f["affectedRules"].as_array().map_or_else(
                            || f["rule"] == rule,
                            |ids| ids.iter().any(|id| id == rule),
                        )
                })
                .count()
        };
        let inv_count = affected("postgres-lock-inventory");
        let pol_count = affected("postgres-sql-statement-policy");
        let ord_v: Vec<_> = verdicts
            .iter()
            .filter(|v| v["file"] == abstain && v["rule"] == "postgres-lock-ordering")
            .collect();
        let pol_v: Vec<_> = verdicts
            .iter()
            .filter(|v| v["file"] == abstain && v["rule"] == "postgres-sql-statement-policy")
            .collect();
        assert!(inv_count > 0, "expected findings for {abstain}");
        assert_eq!(inv_count, pol_count, "{abstain} inventory vs policy");
        assert_eq!(
            inv_count,
            ord_v.len(),
            "{abstain} inventory vs ordering verdicts"
        );
        assert_eq!(
            inv_count,
            pol_v.len(),
            "{abstain} inventory vs policy verdicts"
        );
        for v in ord_v.into_iter().chain(pol_v) {
            assert_eq!(v["status"], "abstain", "{abstain}: {v:?}");
        }
    }
    let proof_rules = recovery;
    assert_eq!(
        proof_rules.len(),
        5,
        "expected exactly 1 banned OFFSET finding per recovery case: {proof_rules:?}"
    );
    for (finding, expected_member) in proof_rules.iter().zip([
        "spec.table = 'catalogs'",
        "plan.table = 'bins'",
        "plan.table = 't63'",
        "plan.table = 'bins'",
        "spec.table = 'catalogs'",
    ]) {
        assert_eq!(finding["rule"], "postgres-no-offset");
        assert_ne!(finding["target"], "unanalyzable");
        assert!(
            finding["message"]
                .as_str()
                .unwrap_or_default()
                .contains(expected_member),
            "expected {expected_member} in {finding:?}"
        );
    }
}

#[test]
fn postgres_issue_8401_check_json_snapshot() {
    let root =
        check_json_snapshot::rules_path("postgres-sql-statement-policy", "issue-8401", "fixture");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "postgres_issue_8401",
        &[("imported_records", root.clone(), root.join("config.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
}
