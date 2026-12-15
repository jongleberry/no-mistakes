use super::*;

#[test]
fn new_shapes_are_off_by_default() {
    let shapes = banned_shapes(&[]).unwrap();
    assert!(shapes.correlated_exists_set_operation);
    assert!(!shapes.not_in_subquery);
    assert!(!shapes.count_for_existence);
}

#[test]
fn unknown_shape_is_still_a_config_error() {
    let Err(error) = banned_shapes(&["not-in-subquery".into(), "sideways".into()]) else {
        panic!("compiled");
    };
    assert!(
        error
            .to_string()
            .contains("unknown bannedShapes value `sideways`"),
        "{error}"
    );
    assert!(
        banned_shapes(&["not-in-subquery".into(), "count-for-existence".into()])
            .unwrap()
            .not_in_subquery
    );
}

#[test]
fn prepared_calls_preserve_quoted_case_and_report_lines() {
    let sql = include_str!(
        "../../../../test-cases/rules/postgres-sql-shape-policy/fixture/banned-functions/names.sql"
    );
    let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
    let options: serde_yaml::Value = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/postgres-sql-shape-policy/configs/banned_name_pg_sleep.yml"
    ))
    .unwrap();
    let options = &options["rules"][0]["options"];
    let shapes = banned_shapes(
        &serde_yaml::from_value::<Vec<String>>(options["bannedShapes"].clone()).unwrap(),
    )
    .unwrap();
    let config: iteration::ShapeOptions =
        serde_yaml::from_value(options["shapeOptions"].clone()).unwrap();
    let names =
        functions::compile(&config.banned_function_call, shapes.banned_function_call).unwrap();
    let evaluator = Evaluator {
        default_search_path: &[],
        shapes: &shapes,
        iteration: &iteration::compile(&config).unwrap(),
        usage: None,
        banned_functions: &names,
    };
    assert_eq!(
        verdicts::judge(BANNED_FUNCTION_CALL, &facts, &evaluator, None).status,
        no_mistakes_postgres_engine::SqlVerdictStatus::Violation
    );
    let hits = functions::located_findings("names.sql", &facts, &shapes, &names, |line| line);
    assert_eq!(
        hits.iter().map(|(_, hit)| hit.line).collect::<Vec<_>>(),
        [1, 2, 3]
    );
}

#[test]
fn branch_verdicts_distinguish_the_enabled_checks_on_one_statement() {
    use no_mistakes_postgres_engine::{extract_sql_statement_facts, SqlVerdictStatus};
    let facts = extract_sql_statement_facts(include_str!(
        "../../../../test-cases/rules/postgres-sql-shape-policy/fixture/fail-shapes/sql/not-in.sql"
    ));
    let shapes = banned_shapes(&[NOT_IN_SUBQUERY.into(), LITERAL_LIMIT.into()]).unwrap();
    let options = iteration::compile(&iteration::ShapeOptions::default()).unwrap();
    let evaluator = Evaluator {
        default_search_path: &[],
        shapes: &shapes,
        iteration: &options,
        usage: None,
        banned_functions: &[],
    };
    let checks = verdicts::enabled_shapes(&shapes);
    assert_eq!(checks, [NOT_IN_SUBQUERY, LITERAL_LIMIT]);
    let violation = verdicts::judge(NOT_IN_SUBQUERY, &facts, &evaluator, None);
    assert_eq!(violation.status, SqlVerdictStatus::Violation);
    assert!(violation.survives_unknown);
    let clear = verdicts::judge(LITERAL_LIMIT, &facts, &evaluator, None);
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);
}
