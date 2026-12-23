use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_idempotent_insert_check_json_snapshot() {
    let rule = "postgres-idempotent-insert";
    // Finding counts, messages, lines, emptiness, and option effects from
    // check_with_files. A copied disabled.sql without the directive is the
    // unsuppressed side.
    let cases = [
        ("insert_without_conflict", "insert-only", "sql.yml"),
        ("do_nothing", "pass-do-nothing", "sql.yml"),
        // One assigned EXCLUDED column proves the WHERE skip.
        ("partial_where", "pass-partial-where", "sql.yml"),
        ("volatile_where_proof", "fail-volatile-proof", "sql.yml"),
        ("not_exists", "pass-not-exists", "sql.yml"),
        ("volatile_update", "fail-volatile", "sql.yml"),
        ("disabled_insert", "disabled-raw", "sql.yml"),
        ("disabled_insert_suppressed", "disabled", "sql.yml"),
        ("disable_directives", "disable-directives", "sql.yml"),
        ("psql_insert", "fail", "psql.yml"),
        ("embedded_skipped", "skip-embedded", "embedded-off.yml"),
        ("unparseable_ignored", "unparseable", "ignore.yml"),
        ("unparseable_flagged", "unparseable", "sql.yml"),
        ("exclude_insert", "insert-only", "exclude-insert.yml"),
        ("include_insert", "insert-only", "include-insert.yml"),
        ("include_missing", "insert-only", "include-missing.yml"),
        ("dynamic_insert", "fail-dynamic", "embedded.yml"),
        (
            "dynamic_insert_ignored",
            "fail-dynamic",
            "dynamic-ignore.yml",
        ),
        (
            "dynamic_insert_advised",
            "fail-dynamic",
            "dynamic-advise.yml",
        ),
        ("embedded_insert", "fail-embedded", "embedded.yml"),
        (
            "embedded_scan_disabled",
            "fail-embedded",
            "embedded-off.yml",
        ),
        (
            "later_trigger_dropped",
            "pass-trigger-dropped-later",
            "sql.yml",
        ),
        (
            "live_before_insert_trigger",
            "fail-live-before-insert-trigger",
            "sql.yml",
        ),
        (
            "trigger_dropped_before_insert",
            "pass-trigger-dropped-before-insert",
            "sql.yml",
        ),
        (
            "trigger_dropped_after_insert",
            "fail-trigger-dropped-after-insert",
            "sql.yml",
        ),
        (
            "trigger_replaced_before_insert",
            "pass-trigger-replaced-before-insert",
            "sql.yml",
        ),
        (
            "trigger_replaced_after_insert",
            "fail-trigger-replaced-after-insert",
            "sql.yml",
        ),
        (
            "embedded_trigger_live",
            "embedded-trigger-final-live",
            "embedded-trigger.yml",
        ),
        (
            "embedded_trigger_dropped",
            "embedded-trigger-final-dropped",
            "embedded-trigger.yml",
        ),
        (
            "embedded_trigger_replaced",
            "embedded-trigger-final-replaced",
            "embedded-trigger.yml",
        ),
        (
            "drop_keywords_in_comments",
            "pass-trigger-drop-keywords-in-comments",
            "sql.yml",
        ),
        (
            "dropped_trigger_keeps_noop_proof",
            "pass-trigger-dropped-rewriter",
            "rewriter.yml",
        ),
        (
            "same_line_create_insert_drop",
            "fail-trigger-same-line-create-insert-drop",
            "sql.yml",
        ),
        (
            "same_line_drop_insert_create",
            "pass-trigger-same-line-drop-insert-create",
            "sql.yml",
        ),
        ("catalog_parity", "parity-suite", "catalog-parity.yml"),
        ("inline_parity", "parity-suite", "inline-parity.yml"),
        (
            "catalog_parity_clean",
            "parity-suite-clean",
            "catalog-parity.yml",
        ),
        (
            "inline_parity_clean",
            "parity-suite-clean",
            "inline-parity.yml",
        ),
        (
            "catalog_precedence_fail",
            "catalog-precedence-fail",
            "catalog.yml",
        ),
        (
            "catalog_precedence_pass",
            "catalog-precedence-pass",
            "catalog.yml",
        ),
        (
            "catalog_inline_fallback_fail",
            "catalog-inline-fallback-fail",
            "catalog.yml",
        ),
        (
            "catalog_inline_fallback_pass",
            "catalog-inline-fallback-pass",
            "catalog.yml",
        ),
        (
            "catalog_unknown_table_fail",
            "catalog-unknown-table-fail",
            "catalog.yml",
        ),
        (
            "catalog_known_table_pass",
            "catalog-known-table-pass",
            "catalog.yml",
        ),
        (
            "catalog_db_qualified_pass",
            "catalog-db-qualified-pass",
            "catalog.yml",
        ),
        (
            "catalog_db_qualified_unknown_fail",
            "catalog-db-qualified-unknown-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_trigger_fail",
            "catalog-partition-trigger-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_missing_parent_fail",
            "catalog-partition-missing-parent-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_pass",
            "catalog-partition-pass",
            "catalog.yml",
        ),
        (
            "catalog_unproven_generated_fail",
            "catalog-unproven-generated-fail",
            "catalog.yml",
        ),
        (
            "catalog_trigger_exceptions_fail",
            "catalog-trigger-exceptions",
            "catalog-exceptions-fail.yml",
        ),
        (
            "catalog_trigger_exceptions_pass",
            "catalog-trigger-exceptions",
            "catalog-exceptions-pass.yml",
        ),
        (
            "catalog_trigger_timeline_pass",
            "catalog-trigger-timeline-pass",
            "catalog.yml",
        ),
        (
            "catalog_malformed_sql",
            "catalog-malformed-sql",
            "catalog.yml",
        ),
        (
            "catalog_missing",
            "catalog-known-table-pass",
            "catalog-missing.yml",
        ),
        (
            "catalog_empty",
            "catalog-known-table-pass",
            "catalog-empty.yml",
        ),
        ("catalog_ordering", "catalog-ordering", "catalog.yml"),
        ("catalog_invalid", "catalog-invalid", "catalog.yml"),
        (
            "insert_before_drop_table_no_catalog",
            "insert-before-drop-table",
            "sql.yml",
        ),
        (
            "insert_before_drop_table_with_catalog",
            "insert-before-drop-table",
            "catalog.yml",
        ),
        (
            "insert_before_drop_arbiter_no_catalog",
            "insert-before-drop-arbiter",
            "sql.yml",
        ),
        (
            "insert_before_drop_arbiter_with_catalog",
            "insert-before-drop-arbiter",
            "catalog.yml",
        ),
        (
            "alter_only_undeclared_upsert_no_catalog",
            "alter-only-undeclared-upsert",
            "sql.yml",
        ),
        (
            "alter_only_undeclared_upsert_with_catalog",
            "alter-only-undeclared-upsert",
            "catalog.yml",
        ),
        (
            "inline_partition_of_pass_no_catalog",
            "inline-partition-of-pass",
            "sql.yml",
        ),
        (
            "inline_partition_of_pass_with_catalog",
            "inline-partition-of-pass",
            "catalog.yml",
        ),
        (
            "inline_partition_of_unproven_no_catalog",
            "inline-partition-of-unproven",
            "sql.yml",
        ),
        (
            "inline_partition_of_unproven_with_catalog",
            "inline-partition-of-unproven",
            "catalog.yml",
        ),
        (
            "inline_like_pass_no_catalog",
            "inline-like-pass",
            "sql.yml",
        ),
        (
            "inline_like_pass_with_catalog",
            "inline-like-pass",
            "catalog.yml",
        ),
        (
            "inline_like_unproven_no_catalog",
            "inline-like-unproven",
            "sql.yml",
        ),
        (
            "inline_like_unproven_with_catalog",
            "inline-like-unproven",
            "catalog.yml",
        ),
        (
            "inline_inherits_pass_no_catalog",
            "inline-inherits-pass",
            "sql.yml",
        ),
        (
            "inline_inherits_pass_with_catalog",
            "inline-inherits-pass",
            "catalog.yml",
        ),
        (
            "inline_inherits_unproven_no_catalog",
            "inline-inherits-unproven",
            "sql.yml",
        ),
        (
            "inline_inherits_unproven_with_catalog",
            "inline-inherits-unproven",
            "catalog.yml",
        ),
        (
            "inline_as_select_pass_no_catalog",
            "inline-as-select-pass",
            "sql.yml",
        ),
        (
            "inline_as_select_pass_with_catalog",
            "inline-as-select-pass",
            "catalog.yml",
        ),
        (
            "inline_as_select_unproven_no_catalog",
            "inline-as-select-unproven",
            "sql.yml",
        ),
        (
            "inline_as_select_unproven_with_catalog",
            "inline-as-select-unproven",
            "catalog.yml",
        ),
        (
            "project_inherited_ordering_no_catalog",
            "project-inherited-ordering",
            "project-no-catalog.yml",
        ),
        (
            "project_inherited_ordering_with_ordering_catalog",
            "project-inherited-ordering",
            "project-catalog.yml",
        ),
        (
            "project_inherited_complete_with_complete_catalog",
            "project-inherited-complete",
            "project-catalog.yml",
        ),
        (
            "catalog_partition_parent_drop_before_pass",
            "catalog-partition-parent-drop-before-pass",
            "catalog.yml",
        ),
        (
            "catalog_partition_parent_drop_before_fail",
            "catalog-partition-parent-drop-before-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_parent_drop_after_fail",
            "catalog-partition-parent-drop-after-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_parent_drop_after_pass",
            "catalog-partition-parent-drop-after-pass",
            "catalog.yml",
        ),
        (
            "catalog_partition_parent_create_fail",
            "catalog-partition-parent-create-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_parent_create_pass",
            "catalog-partition-parent-create-pass",
            "catalog.yml",
        ),
        (
            "catalog_partition_parent_replace_pass",
            "catalog-partition-parent-replace-pass",
            "catalog-replay-safe.yml",
        ),
        (
            "catalog_partition_parent_replace_fail",
            "catalog-partition-parent-replace-fail",
            "catalog-replay-safe.yml",
        ),
        (
            "catalog_partition_parent_drop_recreate_fail",
            "catalog-partition-parent-drop-recreate-fail",
            "catalog-replay-safe.yml",
        ),
        (
            "catalog_partition_parent_drop_recreate_pass",
            "catalog-partition-parent-drop-recreate-pass",
            "catalog-replay-safe.yml",
        ),
        (
            "catalog_partition_two_level_fail",
            "catalog-partition-two-level-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_two_level_pass",
            "catalog-partition-two-level-pass",
            "catalog.yml",
        ),
        (
            "catalog_partition_leaf_own_fail",
            "catalog-partition-leaf-own-fail",
            "catalog.yml",
        ),
        (
            "catalog_partition_leaf_own_pass",
            "catalog-partition-leaf-own-pass",
            "catalog.yml",
        ),
        (
            "do_execute_rule_isolation_all_postgres_rules",
            "do-execute-rule-isolation",
            "",
        ),
    ]
    .map(|(label, fixture, config)| {
        let root = rules_path(rule, "fixture", fixture);
        let cfg = if config.is_empty() {
            root.join(".no-mistakes.yml")
        } else {
            rules_path(rule, "configs", config)
        };
        (label, root, cfg)
    });
    let isolation_root = rules_path(rule, "fixture", "do-execute-rule-isolation");
    let all_pg_cfg = no_mistakes::config::v2::load_v2_config(
        &isolation_root,
        Some(&isolation_root.join(".no-mistakes.yml")),
    )
    .unwrap();
    let configured_pg: std::collections::BTreeSet<_> = all_pg_cfg
        .rules
        .iter()
        .filter(|entry| entry.enabled)
        .map(|entry| entry.rule.as_str())
        .collect();
    let expected_pg: std::collections::BTreeSet<_> =
        no_mistakes::codebase::rules::rule_groups::rules_in_group(
            no_mistakes::codebase::rules::rule_groups::RuleGroup::Postgres,
        )
        .iter()
        .copied()
        .collect();
    assert_eq!(configured_pg, expected_pg);
    assert_saved_fixture("postgres_idempotent_insert", &cases);
}

/// Subscripted conflict targets, `NOT EXISTS` polarity, and SQL that declares or
/// locks without inserting.
#[test]
fn postgres_idempotent_insert_replay_proof_check_json_snapshot() {
    #[rustfmt::skip]
    let cases = [
        ("subscripts", "subscript-targets", "sql.yml"),
        ("subscripts_catalog", "subscript-targets", "replay-catalog.yml"),
        ("subscripts_convergence_off", "subscript-targets", "subscripts-no-convergence.yml"),
        ("subscripts_volatility_off", "subscript-targets", "subscripts-no-volatility.yml"),
        ("subscripts_excluded", "subscript-targets", "subscripts-exclude.yml"),
        ("subscripts_project", "subscript-targets", "subscripts-project.yml"),
        ("stable", "stable-subscripts", "sql.yml"), ("stable_catalog", "stable-subscripts", "replay-catalog.yml"),
        ("stable_no_arbiter", "stable-subscripts", "subscripts-no-arbiter-catalog.yml"), ("qualified", "qualified-subscripts", "sql.yml"),
        ("constraint", "constraint-subscripts", "sql.yml"), ("constraint_no_arbiter", "constraint-subscripts", "subscripts-no-arbiter.yml"),
        ("volatile", "volatile-subscripts", "sql.yml"), ("volatile_convergence_off", "volatile-subscripts", "subscripts-no-convergence.yml"),
        ("volatile_volatility_off", "volatile-subscripts", "subscripts-no-volatility.yml"),
        ("lists", "column-lists", "sql.yml"), ("lists_convergence_off", "column-lists", "subscripts-no-convergence.yml"),
        ("lists_catalog", "column-lists-catalog", "replay-catalog.yml"), ("lists_catalog_convergence_off", "column-lists-catalog", "lists-catalog-no-convergence.yml"),
        ("values", "volatile-values", "sql.yml"), ("values_convergence_off", "volatile-values", "subscripts-no-convergence.yml"),
        ("values_volatility_off", "volatile-values", "subscripts-no-volatility.yml"),
        ("lists_excluded", "column-lists", "subscripts-exclude.yml"), ("values_excluded", "volatile-values", "subscripts-exclude.yml"),
        ("values_project", "volatile-values", "subscripts-project.yml"),
        ("not_exists", "not-exists-polarity", "sql.yml"), ("not_exists_catalog", "not-exists-polarity", "replay-catalog.yml"),
        ("atomic", "atomic-declarations", "sql.yml"), ("atomic_catalog", "atomic-declarations", "replay-catalog.yml"),
        ("do_lock", "do-lock-table", "sql.yml"), ("do_lock_catalog", "do-lock-table", "replay-catalog.yml"),
        ("partial_excluded", "partial-excluded", "sql.yml"),
        ("query_order", "query-order", "query-order.yml"), ("query_order_catalog", "query-order", "query-order-catalog.yml"),
        ("replay_gap", "replay-gap", "replay-gap.yml"),
        ("history_rename", "history-rename", "history.yml"), ("history_versions", "history-versions", "history.yml"),
        ("saved_versions", "saved-versions", "catalog.yml"),
        ("temp_index", "temp-index", "query-order-catalog.yml"),
        ("declared_schema", "declared-schema", "declared-schema.yml"),
        ("declared_schema_migrated", "declared-schema-migrated", "declared-schema.yml"),
        ("shadow_other_file", "shadow-other-file", "query-order-catalog.yml"),
    ]
    .map(|(label, fixture, config)| {
        let rule = "postgres-idempotent-insert";
        let fixture = rules_path(rule, "fixture", fixture);
        (label, fixture, rules_path(rule, "configs", config))
    });
    assert_saved_fixture("rule_snapshot_postgres_idempotent_insert_replay_proof", &cases);
}

#[test]
fn postgres_idempotent_insert_catalog_facts_check_json_snapshot() {
    let cases = [
        ("replayed_catalog", "migration-catalog"),
        ("replayed_history", "migration-history"),
        ("replayed_partial", "migration-partial"),
        ("replayed_unmatched", "migration-unmatched"),
        ("named_constraint_inline", "named-inline"),
        ("named_constraint_catalog", "named-catalog"),
    ]
    .map(|(label, fixture)| {
        let root = rules_path("postgres-idempotent-insert", "fixture", fixture);
        let config = root.join(".no-mistakes.yml");
        (label, root, config)
    });
    assert_saved_fixture("postgres_idempotent_insert_catalog_facts", &cases);
}
