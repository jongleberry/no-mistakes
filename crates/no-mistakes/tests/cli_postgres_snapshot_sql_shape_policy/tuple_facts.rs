use super::super::check_json_snapshot::rules_path;

#[test]
fn postgres_sql_shape_policy_tuple_facts_name_every_column() {
    use no_mistakes::codebase::postgres::statements::extract_sql_statement_facts;
    use no_mistakes::codebase::postgres::SqlValueForm;

    let sql = std::fs::read_to_string(
        rules_path("postgres-sql-shape-policy", "fixture", "catalog-predicates")
            .join("upserts/writes.sql"),
    )
    .unwrap();
    let facts = extract_sql_statement_facts(&sql);
    let tuple = facts
        .inserts
        .iter()
        .find(|insert| insert.line == 35)
        .unwrap();
    let conflict = tuple.on_conflict.as_ref().unwrap();
    let assignments: Vec<_> = conflict
        .assignments
        .iter()
        .map(|fact| (fact.column.as_str(), fact.form.clone()))
        .collect();
    let excluded = |column: &str| SqlValueForm::Excluded {
        column: column.to_string(),
    };
    assert_eq!(
        assignments,
        [
            ("user_id", excluded("user_id")),
            ("item_id", excluded("item_id"))
        ]
    );
    assert_eq!(tuple.overwritten_columns, ["user_id", "item_id"]);
}
