use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_sql_shape_policy_scoped_replay_check_json_snapshot() {
    let fixture = rules_path("postgres-sql-shape-policy", "fixture", "scoped-replay");
    let config = fixture.join(".no-mistakes.yml");
    assert_saved_fixture(
        "postgres_sql_shape_policy_scoped_replay",
        &[("scoped_replay", fixture, config)],
    );
}

#[test]
fn postgres_sql_shape_policy_imported_constant_holes_check_json_snapshot() {
    assert_saved_fixture(
        "postgres_sql_shape_policy_imported_constant_holes",
        &[(
            "imported_constant_holes",
            rules_path(
                "postgres-lock-inventory",
                "fixture",
                "imported-constant-holes",
            ),
            rules_path(
                "postgres-sql-shape-policy",
                "configs",
                "imported_constant_holes.yml",
            ),
        )],
    );
}

#[test]
fn postgres_sql_shape_policy_noop_upsert_check_json_snapshot() {
    let rule = "postgres-sql-shape-policy";
    let fixture = rules_path(rule, "fixture", "noop-upsert");
    assert_saved_fixture(
        "postgres_sql_shape_policy_noop_upsert",
        &[
            (
                "enabled",
                fixture.clone(),
                rules_path(rule, "configs", "noop-upsert.yml"),
            ),
            (
                "different_representation",
                rules_path(rule, "fixture", "upsert-key-representation"),
                rules_path(rule, "configs", "noop-upsert.yml"),
            ),
            (
                "default",
                fixture,
                rules_path(rule, "configs", "schema-001.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_sql_shape_policy_union_per_item_check_json_snapshot() {
    let rule = "postgres-sql-shape-policy";
    assert_saved_fixture(
        "postgres_sql_shape_policy_union_per_item",
        &[
            ("union_per_item", "union_per_item.yml"),
            ("invalid_fail", "union_per_item_invalid_fail.yml"),
            ("invalid_advise", "union_per_item_invalid_advise.yml"),
            ("invalid_ignore", "union_per_item_invalid_ignore.yml"),
        ]
        .map(|(label, config)| {
            (
                label,
                rules_path(rule, "fixture", "union-per-item"),
                rules_path(rule, "configs", config),
            )
        }),
    );
}

#[test]
fn postgres_sql_shape_policy_lookup_insert_before_read_check_json_snapshot() {
    let rule = "postgres-sql-shape-policy";
    assert_saved_fixture(
        "postgres_sql_shape_policy_lookup_insert_before_read",
        &[(
            "lookup_insert_before_read",
            rules_path(rule, "fixture", "lookup-insert"),
            rules_path(rule, "configs", "lookup_insert_before_read.yml"),
        )],
    );
}
