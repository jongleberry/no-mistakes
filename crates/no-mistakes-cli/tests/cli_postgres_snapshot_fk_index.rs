use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_fk_index_check_json_snapshot() {
    let rule = "postgres-fk-index";
    let migrations = "migrations.yml";
    let cases = [
        ("missing_index", "fail", migrations),
        ("btree_index", "pass", migrations),
        ("repeated_inline", "repeated-inline", migrations),
        ("same_line_directive", "directive", migrations),
        ("allowed_column", "allow", "allowed-columns.yml"),
        ("stale_allowed_column", "stale", "stale-column.yml"),
        ("gin_index", "gin", migrations),
        ("allowed_table", "fail", "allowed-tables.yml"),
        ("stale_allowed_table", "pass", "stale-tables.yml"),
        ("directive_mismatch", "directive", "allow-directive.yml"),
        ("hash_index", "hash", migrations),
        ("case_insensitive_column", "case-insensitive", migrations),
        ("partial_not_null", "partial-not-null", migrations),
        ("partial_other_column", "partial-other", migrations),
        ("leading_column_mismatch", "leading-other", migrations),
        ("schema_qualified_index", "schema-qualified", migrations),
        // A bare `--` comment is not an allow directive.
        ("empty_directive", "empty-directive", migrations),
        (
            "custom_directive",
            "custom-directive",
            "allow-directive.yml",
        ),
        ("history_reported", "history-reported", migrations),
        ("history_clean", "history-clean", migrations),
        ("history_unproven", "history-unproven", migrations),
        ("history_scopes", "history-scopes", migrations),
        ("history_rollbacks", "history-rollbacks", migrations),
        ("history_opaque", "history-opaque", migrations),
        // The replay never applied a statement: the written migrations decide.
        ("unapplied_file_order", "unapplied-file-order", migrations),
        (
            "unapplied_file_order_allowed",
            "unapplied-file-order",
            "allowed-columns.yml",
        ),
        ("unapplied_search_path", "unapplied-search-path", migrations),
        ("unapplied_index_first", "unapplied-index-first", migrations),
        (
            "rollback_deploy_revert",
            "rollback-deploy-revert",
            migrations,
        ),
        ("rollback_goose_column", "rollback-goose-column", migrations),
        ("rollback_down_folder", "rollback-down-folder", migrations),
        ("rollback_cascade", "rollback-cascade", migrations),
        ("other_cascade", "other-cascade", migrations),
        ("reversible_files", "reversible-files", migrations),
        // Rollbacks that the replay leaves out, and ones that it only suspects.
        ("inline_rollback", "inline-rollback", migrations),
        ("rollback_pairs", "rollback-pairs", migrations),
        ("rollback_folders", "rollback-folders", migrations),
        ("rollback_unmarked", "rollback-unmarked", migrations),
        ("same_date", "same-date", migrations),
        ("drop_then_change", "drop-then-change", migrations),
        (
            "allowed_dropped_key",
            "allowed-dropped-key",
            "allowed-dropped-key.yml",
        ),
        ("key_beside_check", "key-beside-check", migrations),
        // Statements that change an index and leave it in place.
        ("dynamic_index_rename", "dynamic-index-rename", migrations),
        ("dynamic_index_names", "dynamic-index-names", migrations),
        ("dynamic_index_changes", "dynamic-index-changes", migrations),
        ("dynamic_index_drop", "dynamic-index-drop", migrations),
        ("exclude_constraint", "exclude-constraint", migrations),
        ("dynamic_index_swap", "dynamic-index-swap", migrations),
        (
            "dynamic_index_joined_rename",
            "dynamic-index-joined-rename",
            migrations,
        ),
        // A block that may also run another text.
        (
            "dynamic_index_joined_drop",
            "dynamic-index-joined-drop",
            migrations,
        ),
        ("dynamic_index_unread", "dynamic-index-unread", migrations),
        (
            "dynamic_index_unread_comment",
            "dynamic-index-unread-comment",
            migrations,
        ),
        (
            "dynamic_index_branches",
            "dynamic-index-branches",
            migrations,
        ),
        (
            "dynamic_index_branch_names",
            "dynamic-index-branch-names",
            migrations,
        ),
        // Indexes that no migration creates.
        (
            "undeclared_index_rename",
            "undeclared-index-rename",
            migrations,
        ),
        (
            "undeclared_index_attach",
            "undeclared-index-attach",
            migrations,
        ),
        (
            "allowed_found_index",
            "allowed-found-index",
            "allowed-found-index.yml",
        ),
        (
            "history_unproven_report",
            "history-unproven",
            "history-report.yml",
        ),
        (
            "history_first_file_only",
            "history-reported",
            "first-file.yml",
        ),
        (
            "history_change_excluded",
            "history-reported",
            "exclude-change.yml",
        ),
        ("history_stale_table", "history-clean", "history-stale.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    });
    assert_saved_fixture("postgres_fk_index", &cases);
}

#[test]
fn postgres_goose_forward_schema() {
    let cases = [
        "goose-drop",
        "goose-alter",
        "goose-catalog",
        "goose-policy",
        "rollback-gaps",
        "rollback-name",
        "rollback-index",
        "rollback-settings",
    ]
    .map(|name| {
        let root = rules_path("postgres-fk-index", "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    assert_saved_fixture("postgres_goose_forward_schema", &cases);
}
