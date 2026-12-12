use super::{assert_saved_fixture, rules_path};

#[test]
fn postgres_sql_shape_policy_query_expressions_check_json_snapshot() {
    let rule = "postgres-sql-shape-policy";
    let cases = [
        (
            "query_expressions",
            "query-expressions",
            rules_path(rule, "configs", "query-expressions.yml"),
        ),
        (
            "count_boolean_columns",
            "count-boolean-columns",
            Default::default(),
        ),
        (
            "count_boolean_scope",
            "count-boolean-columns",
            rules_path(rule, "configs", "count-boolean-scope.yml"),
        ),
    ]
    .map(|(name, fixture, config)| (name, rules_path(rule, "fixture", fixture), config));
    assert_saved_fixture("postgres_sql_shape_policy_query_expressions", &cases);
}
