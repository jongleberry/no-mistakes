use super::target_identity;
use crate::statements::keyed_lookups::select_item_expr;
use sqlparser::ast::Statement;

#[test]
fn target_reuse_resolves_local_clauses_and_builtin_literals() {
    let root = crate::test_support::rule_fixture_root("postgres-no-duplicate-keyed-lookups");
    let sql =
        std::fs::read_to_string(root.join("review-followups/facts/target-identities.sql")).unwrap();
    let statements = crate::parse::parse_postgres_sql(&sql).unwrap();
    assert_eq!(statements.len(), 5);
    for (statement, is_same) in statements.into_iter().zip([true, false, true, true, true]) {
        let Statement::Query(query) = statement else {
            panic!("expected SELECT");
        };
        let slots = &query.body.as_select().unwrap().projection;
        let [left, right] = slots.as_slice() else {
            panic!("expected a pair of lookup expressions");
        };
        let left = target_identity(select_item_expr(left).unwrap());
        let right = target_identity(select_item_expr(right).unwrap());
        assert_eq!(left == right, is_same, "{left} compared with {right}");
    }
}
