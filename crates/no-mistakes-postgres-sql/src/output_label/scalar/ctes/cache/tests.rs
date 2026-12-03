use super::{LayoutCache, MAX_CTE_LAYOUT_VISITS};
use sqlparser::{ast::Statement, dialect::PostgreSqlDialect, parser::Parser};

#[test]
fn take_visit_stays_exhausted_at_the_inference_limit() {
    let cache = LayoutCache::default();
    for _ in 0..MAX_CTE_LAYOUT_VISITS {
        assert!(cache.take_visit());
    }
    assert!(!cache.take_visit());
    assert!(!cache.take_visit());

    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/output-label-scope-boundaries.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let Statement::Query(query) = &statements[1] else {
        panic!("expected a saved SELECT");
    };
    let scope = super::super::root_scope(query, None, &cache);
    assert_eq!(scope.output("outer_cte"), None);
}
