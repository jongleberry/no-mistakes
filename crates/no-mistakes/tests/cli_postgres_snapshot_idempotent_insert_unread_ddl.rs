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
        ("copies", "unread-ddl-copies", "unread-ddl"),
        ("trigger", "unread-ddl-trigger", "unread-ddl-trigger"),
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

/// Other catalog rules keep judging after a statement that changes nothing they read.
#[test]
fn postgres_column_naming_unread_ddl_check_json_snapshot() {
    let cases = [
        "columns-kept",
        "sequence-renamed",
        "sequence-renamed-catalog",
        "sequence-moved",
        "sequence-owned",
        "sequence-unknown-action",
        "type-moved",
    ]
    .map(|config| {
        let rule = "postgres-column-naming";
        let path = rules_path(rule, "configs", &format!("unread-{config}.yml"));
        (config, rules_path(rule, "fixture", "unread-ddl"), path)
    });
    assert_saved_fixture("postgres_column_naming_unread_ddl", &cases);
}

/// A saved catalog that only lists columns decides the type of a copied column, and a
/// copy needs no more evidence than that, also when gaps are errors.
#[test]
fn postgres_column_naming_copies_of_a_renamed_type_check_json_snapshot() {
    let cases = ["type-renamed", "type-renamed-error"].map(|config| {
        let rule = "postgres-column-naming";
        let path = rules_path(rule, "configs", &format!("unread-{config}.yml"));
        let root = rules_path(rule, "fixture", "unread-ddl-renamed-type");
        (config, root, path)
    });
    assert_saved_fixture("postgres_column_naming_renamed_type", &cases);
}
