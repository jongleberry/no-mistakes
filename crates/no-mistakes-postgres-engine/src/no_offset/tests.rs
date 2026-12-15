use super::*;
use no_mistakes_postgres_sql::OffsetUse;

#[test]
fn non_analyzing_explain_does_not_execute_the_offset_query() {
    let root =
        crate::test_support::rule_fixture_root("postgres-no-offset").join("review-followups");
    let path = root.join("db/explain.sql");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        sites(&crate::extract_sql_statement_facts(&text))
            .map(|(_, fact)| (fact.line, fact.kind))
            .collect::<Vec<_>>(),
        [
            (3, OffsetUse::Other),
            (4, OffsetUse::Zero),
            (5, OffsetUse::Other),
            (7, OffsetUse::Other),
        ]
    );
}
