use super::{scan::finding, BannedShapes, CONSTANT_MATERIALIZED_CTE, COUNT_BOOLEAN_EXPRESSION};
use crate::codebase::postgres::{statements::SqlFactSite, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlQueryShape;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn located_findings<'a>(
    file: &'a str,
    facts: &'a SqlStatementFileFacts,
    shapes: &'a BannedShapes,
    line_at: impl Fn(usize) -> usize + 'a,
) -> impl Iterator<Item = (SqlFactSite, RuleFinding)> + 'a {
    facts.query_shapes.iter().enumerate().filter_map(move |(index, fact)| {
        let (target, message) = match fact.shape {
            SqlQueryShape::ConstantMaterializedCte if shapes.constant_materialized_cte => (
                CONSTANT_MATERIALIZED_CTE,
                "A MATERIALIZED CTE wraps only bind parameters or constants. Use those expressions directly.",
            ),
            SqlQueryShape::CountBooleanExpression if shapes.count_boolean_expression => (
                COUNT_BOOLEAN_EXPRESSION,
                "COUNT(boolean expression) counts both true and false values. Use COUNT(*) FILTER (WHERE ...) to count true values.",
            ),
            _ => return None,
        };
        Some((SqlFactSite::QueryShape(index), finding(file, line_at(fact.line), message, target)))
    })
}
