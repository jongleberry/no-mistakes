use super::check_json_snapshot::{assert_saved_fixture, rules_path};

/// Migration statements the replay cannot read make only the tables they can change
/// uncertain, and the finding names the statement.
#[test]
fn postgres_idempotent_insert_unread_ddl_check_json_snapshot() {
    let cases = [
        ("columns_kept", "unread-ddl", "unread-ddl"),
        ("columns_kept_exclude", "unread-ddl", "unread-ddl-exclude"),
        ("columns_kept_project", "unread-ddl", "unread-ddl-project"),
        ("own_table", "unread-own-table", "unread-ddl"),
        any_table("split_partition", "unread-any-table-split-partition"),
        any_table("unknown_table", "unread-any-table-unknown-table"),
        any_table("all_in_tablespace", "unread-any-table-all-in-tablespace"),
        any_table("placeholder_table", "unread-any-table-placeholder-table"),
        any_table("rename_schema", "unread-any-table-rename-schema"),
        any_table(
            "unknown_search_path",
            "unread-any-table-unknown-search-path",
        ),
        any_table("not_sql", "unread-any-table-not-sql"),
    ]
    .map(|(label, fixture, config)| {
        let rule = "postgres-idempotent-insert";
        let config = rules_path(rule, "configs", &format!("{config}.yml"));
        (label, rules_path(rule, "fixture", fixture), config)
    });
    assert_saved_fixture("postgres_idempotent_insert_unread_ddl", &cases);
}

fn any_table(
    label: &'static str,
    config: &'static str,
) -> (&'static str, &'static str, &'static str) {
    (label, "unread-any-table", config)
}
