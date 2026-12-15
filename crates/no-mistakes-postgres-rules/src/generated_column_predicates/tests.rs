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
