use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_constraint_validate_check_json_snapshot() {
    let rule = "postgres-constraint-validate";
    // These are the output cases formerly asserted in the rule's unit module.
    // Snapshot the complete findings, retaining counts, messages, and clean cases.
    let cases = [
        (
            "not_valid_without_validate",
            "fail-missing",
            "migration.yml",
        ),
        (
            "implicit_check_name",
            "fail-generated-missing",
            "migration.yml",
        ),
        ("validate_without_not_valid", "fail-orphan", "migration.yml"),
        ("paired", "pass", "migration.yml"),
        (
            "postgres_regression_sql",
            "pass-postgres-regress",
            "migration.yml",
        ),
        ("paired_do_block", "pass-do-block", "migration.yml"),
        (
            "paired_do_block_ignore_recovery",
            "pass-do-block",
            "ignore.yml",
        ),
        (
            "paired_column_specific_set_null",
            "pass-set-null-columns",
            "migration.yml",
        ),
        ("paired_set_null", "pass-set-null", "migration.yml"),
        // Both child_topic_result_fk and child_other_fk must remain findings.
        (
            "unmatched_column_specific_set_null",
            "fail-set-null-columns",
            "migration.yml",
        ),
        (
            "do_block_without_validate",
            "fail-do-missing",
            "migration.yml",
        ),
        ("disable_file", "disable-file", "migration.yml"),
        ("disable_lines", "disable-lines", "migration.yml"),
        ("history_reported", "history-reported", "migrations.yml"),
        ("history_clean", "history-clean", "migrations.yml"),
        ("history_unproven", "history-unproven", "migrations.yml"),
        ("history_scopes", "history-scopes", "migrations.yml"),
        ("history_rollbacks", "history-rollbacks", "migrations.yml"),
        ("history_guarded", "history-guarded", "migrations.yml"),
        // The replay never applied a statement: the written migrations decide.
        ("unapplied_file_order", "unapplied-file-order", "migrations.yml"),
        ("unapplied_search_path", "unapplied-search-path", "migrations.yml"),
        ("rollback_deploy_revert", "rollback-deploy-revert", "migrations.yml"),
        ("rollback_down_folder", "rollback-down-folder", "migrations.yml"),
        // Rollbacks that the replay leaves out, and ones that it only suspects.
        ("inline_rollback", "inline-rollback", "migrations.yml"),
        ("rollback_pairs", "rollback-pairs", "migrations.yml"),
        ("rollback_unmarked", "rollback-unmarked", "migrations.yml"),
        ("rollback_validate", "rollback-validate", "migrations.yml"),
        ("same_date", "same-date", "migrations.yml"),
        ("rename_around_drop", "rename-around-drop", "migrations.yml"),
        ("number_order", "number-order", "migrations.yml"),
        ("dynamic_index_rename", "dynamic-index-rename", "migrations.yml"),
        ("dynamic_index_unread", "dynamic-index-unread", "migrations.yml"),
        (
            "undeclared_index_rename",
            "undeclared-index-rename",
            "migrations.yml",
        ),
        ("history_unproven_ignore", "history-unproven", "history-ignore.yml"),
        ("history_change_excluded", "history-reported", "exclude-change.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    });
    assert_saved_fixture("postgres_constraint_validate", &cases);
}
