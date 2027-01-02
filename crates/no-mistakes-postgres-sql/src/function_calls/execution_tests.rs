use super::*;

#[test]
fn policy_projection_excludes_plan_only_calls_without_changing_syntactic_calls() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/function-call-clauses/explain.sql"
    ));
    let statements = crate::parse::parse_postgres_sql(sql).unwrap();
    let mut syntactic = Vec::new();
    let mut executed = Vec::new();
    for statement in &statements {
        collect(statement, &mut syntactic);
        let _ = collect_executed(statement, &mut executed);
    }
    assert_eq!(syntactic.len(), 6);
    assert_eq!(executed.len(), 3);
    assert_eq!(
        executed.iter().map(|call| call.line).collect::<Vec<_>>(),
        [5, 6, 7]
    );
    let unknown =
        crate::parse::parse_postgres_sql("EXPLAIN (ANALYZE, RANGE_TABLE) SELECT pg_sleep(1)")
            .unwrap();
    let mut unknown_calls = Vec::new();
    assert_eq!(
        collect_executed(&unknown[0], &mut unknown_calls),
        crate::statements::ExecutedWalk::Unknown
    );
    assert!(unknown_calls.is_empty());
}
