macro_rules! predicate_sql {
    ($case:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-generated-column-predicates/unit-fixture/predicate-replay/", $case))
    };
}

#[test]
fn default_predicate_policy_enables_all_supported_clauses() {
    use super::{compile::compile_options, Options, SqlColumnClause};
    let policy = compile_options(&Options::default()).unwrap();
    for clause in [
        SqlColumnClause::Where,
        SqlColumnClause::Join,
        SqlColumnClause::OrderBy,
    ] {
        assert!(policy.clause_enabled(clause));
    }
}

#[test]
fn earlier_predicate_survives_an_empty_final_catalog() {
    use super::{compile::compile_options, Evaluation, Options};
    use no_mistakes_postgres_sql::{extract_migration_facts, extract_sql_statement_facts};

    let source = predicate_sql!("before-drop.sql");
    let mut first = extract_migration_facts(source);
    first.path = "01.sql".into();
    let mut last = extract_migration_facts(predicate_sql!("drop-last.sql"));
    last.path = "02.sql".into();
    let mut statements = extract_sql_statement_facts(source);
    statements.path = first.path.clone();
    let options = compile_options(&Options::default()).unwrap();
    let (evaluation, _) =
        Evaluation::prepare(&[&first, &last], &options, &[], |_, _, _, _| unreachable!());
    let mut lines = Vec::new();
    evaluation.unwrap().evaluate(
        "01.sql",
        &statements,
        source,
        |_, finding| lines.push(finding.line),
        |_| panic!("unexpected advisory"),
    );
    assert_eq!(lines, [2]);
}
