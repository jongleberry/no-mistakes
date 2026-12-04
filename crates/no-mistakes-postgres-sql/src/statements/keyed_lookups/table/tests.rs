use super::{derived_query, derived_values_shape, query_values_shape};
use sqlparser::ast::{Expr, SelectItem, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn both_values_shape_lookups_defer_wildcard_expansion() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/values-wildcard-shape.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let widths: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let select = query.body.as_select().unwrap();
            let [SelectItem::UnnamedExpr(Expr::Subquery(inner))] = select.projection.as_slice()
            else {
                panic!("expected a scalar subquery");
            };
            let relation = &inner.body.as_select().unwrap().from[0].relation;
            (
                derived_values_shape(relation).map(|(width, _)| width),
                derived_query(relation)
                    .and_then(|(query, alias)| query_values_shape(query, alias))
                    .map(|(width, _)| width),
            )
        })
        .collect();
    assert_eq!(widths, [(None, None), (None, None), (Some(2), Some(2))]);
}
