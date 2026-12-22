#[test]
fn postgres_table_shape_selectors_check_json_snapshot() {
    let rule = "postgres-table-shape";
    let selector = |name: &str| rules_path(rule, "fixture/selectors", name);
    let uuidv7 = selector("uuidv7-created-at");
    let minor = selector("minor-units");
    let stored = selector("stored-only");
    let dollar = selector("literal-dollar");
    let unanalyzable = selector("unanalyzable-expr");
    let scope = selector("scope-narrowing");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_selectors",
        &[
            (
                "uuidv7_created_at",
                uuidv7.clone(),
                uuidv7.join(".no-mistakes.yml"),
            ),
            (
                "uuidv7_qualified_fn",
                uuidv7.clone(),
                uuidv7.join("qualified-fn.yml"),
            ),
            (
                "minor_units",
                minor.clone(),
                minor.join(".no-mistakes.yml"),
            ),
            (
                "minor_units_named_capture",
                minor.clone(),
                minor.join("named-capture.yml"),
            ),
            (
                "minor_units_typed",
                minor,
                selector("minor-units").join("typed-names.yml"),
            ),
            (
                "literal_dollar",
                dollar.clone(),
                dollar.join(".no-mistakes.yml"),
            ),
            (
                "stored_only",
                stored.clone(),
                stored.join(".no-mistakes.yml"),
            ),
            (
                "stored_only_default_off",
                stored,
                selector("stored-only").join("default-off.yml"),
            ),
            (
                "unanalyzable_expr",
                unanalyzable.clone(),
                unanalyzable.join(".no-mistakes.yml"),
            ),
            (
                "scope_narrowing",
                scope.clone(),
                scope.join(".no-mistakes.yml"),
            ),
            (
                "incomplete_pk",
                scope,
                selector("scope-narrowing").join("incomplete.yml"),
            ),
            (
                "invalid_capture",
                unanalyzable.clone(),
                rules_path(rule, "configs", "invalid-capture.yml"),
            ),
            (
                "invalid_column_pattern",
                unanalyzable,
                rules_path(rule, "configs", "invalid-column-pattern.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(report["invalid_capture"]["exitCode"], 2);
    assert_eq!(report["invalid_column_pattern"]["exitCode"], 2);
}
