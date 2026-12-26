use crate::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_explicit_columns_parenthesized_row_wildcards_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_parenthesized_row_wildcards",
        &[
            (
                "complete_statements",
                rules_path(rule, "fixture", "parenthesized-row-wildcards"),
                rules_path(rule, "configs", "parenthesized-row-wildcards.yml"),
            ),
            (
                "fragments",
                rules_path(rule, "fixture", "parenthesized-row-wildcards"),
                rules_path(rule, "configs", "parenthesized-row-wildcards-fragments.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_explicit_columns_issue_7173_alias_overlay_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    let root = rules_path(rule, "fixture", "issue-7173-alias-overlay");
    assert_saved_fixture(
        "postgres_explicit_columns_issue_7173_alias_overlay",
        &[("alias_overlay", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_explicit_columns_issue_7184_derived_columns_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    let root = rules_path(rule, "fixture", "issue-7184-derived-columns");
    assert_saved_fixture(
        "postgres_explicit_columns_issue_7184_derived_columns",
        &[
            ("fail", root.clone(), root.join(".no-mistakes.yml")),
            ("ignore", root.clone(), root.join("ignore.yml")),
        ],
    );
}

#[test]
fn postgres_explicit_columns_row_wildcard_siblings_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_row_wildcard_siblings",
        &[(
            "same_scope",
            rules_path(rule, "fixture", "parenthesized-row-wildcards"),
            rules_path(rule, "configs", "row-wildcard-siblings.yml"),
        )],
    );
}

#[test]
fn postgres_explicit_columns_column_types_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    let cases = ["known", "unknown", "scalar", "shadowed"].map(|case| {
        (
            case,
            rules_path(rule, "fixture", &format!("column-type-{case}")),
            rules_path(rule, "configs", "column-type.yml"),
        )
    });
    assert_saved_fixture("postgres_explicit_columns_column_types", &cases);
}

#[test]
fn postgres_column_resolution_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_column_resolution",
        &[(
            "scopes_and_precedence",
            rules_path(rule, "fixture", "parenthesized-row-wildcards"),
            rules_path(rule, "configs", "resolution.yml"),
        )],
    );
}

#[test]
fn postgres_precision_check_json_snapshot() {
    let cases = [
        ("postgres-explicit-columns", "merge-returning"),
        ("postgres-explicit-columns", "returning-aliases"),
        ("postgres-bounded-statements", "aggregate-scalar"),
        ("postgres-bounded-statements", "standalone-index"),
    ]
    .map(|(rule, case)| {
        let root = rules_path(rule, "fixture", case);
        let config = root.join("config.yml");
        (case, root, config)
    });
    assert_saved_fixture("postgres_precision", &cases);
}
