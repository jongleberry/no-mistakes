use super::*;

impl LocalFunctions {
    pub(crate) fn collect(program: &Program<'_>, source: &str, trusted: &[TrustedSqlTag]) -> Self {
        collection::collect(program, source, trusted, &[])
    }
}

#[test]
fn collect_heads_recognizes_configured_and_builtin_tags() {
    let path = crate::test_support::rule_fixture_root("postgres-sql-verdicts")
        .join("opaque-tail/src/query.ts");
    let source = std::fs::read_to_string(&path).expect("saved fixture");
    let trusted = [TrustedSqlTag {
        module: "@example/db".to_owned(),
        name: "sql".to_owned(),
    }];
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        let functions = LocalFunctions::collect_heads(program, &trusted);
        let tags = functions.imported_sql_tags();
        assert!(tags.contains("sql"));
        assert!(tags.contains("SQL"));
        assert!(!tags.contains("query"));
    })
    .expect("parse saved fixture");
}
