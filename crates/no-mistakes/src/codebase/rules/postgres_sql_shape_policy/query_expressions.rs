use super::{scan::finding, BannedShapes, CONSTANT_MATERIALIZED_CTE, COUNT_BOOLEAN_EXPRESSION};
use crate::codebase::postgres::{statements::SqlFactSite, SchemaCatalog, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlQueryShape;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn located_findings<'a>(
    file: &'a str,
    facts: &'a SqlStatementFileFacts,
    shapes: &'a BannedShapes,
    catalog: Option<&'a SchemaCatalog>,
    line_at: impl Fn(usize) -> usize + 'a,
) -> impl Iterator<Item = (SqlFactSite, RuleFinding)> + 'a {
    facts.query_shapes.iter().enumerate().filter_map(move |(index, fact)| {
        let (target, message) = match &fact.shape {
            SqlQueryShape::ConstantMaterializedCte if shapes.constant_materialized_cte => (
                CONSTANT_MATERIALIZED_CTE,
                "A MATERIALIZED CTE wraps only bind parameters or constants. Use those expressions directly.",
            ),
            shape if shapes.count_boolean_expression && boolean_count(shape, catalog) => (
                COUNT_BOOLEAN_EXPRESSION,
                "COUNT(boolean expression) counts both true and false values. Use COUNT(*) FILTER (WHERE ...) to count true values.",
            ),
            _ => return None,
        };
        Some((SqlFactSite::QueryShape(index), finding(file, line_at(fact.line), message, target)))
    })
}

fn boolean_count(shape: &SqlQueryShape, catalog: Option<&SchemaCatalog>) -> bool {
    match shape {
        SqlQueryShape::CountBooleanExpression => true,
        SqlQueryShape::CountColumn { table, column } => catalog
            .and_then(|catalog| catalog.bounded_relation(table))
            .is_some_and(|table| {
                table.columns.iter().any(|candidate| {
                    candidate.name == *column
                        && candidate.type_uncertainty.is_none()
                        && candidate.data_type == "boolean"
                })
            }),
        SqlQueryShape::ConstantMaterializedCte => false,
    }
}
