use super::{finding, Evaluator, CONSTANT_MATERIALIZED_CTE, COUNT_BOOLEAN_EXPRESSION};
use no_mistakes_postgres_engine::{
    sql_shape_policy::count_message, SchemaCatalog, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statement_facts::{SqlFactSite, SqlQueryShape};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn located_findings<'a>(
    file: &'a str,
    facts: &'a SqlStatementFileFacts,
    opts: &'a Evaluator<'a>,
    catalog: Option<&'a SchemaCatalog>,
    line_at: impl Fn(usize) -> usize + 'a,
) -> impl Iterator<Item = (SqlFactSite, RuleFinding)> + 'a {
    facts.query_shapes.iter().enumerate().filter_map(move |(index, fact)| {
        let (target, message) = match &fact.shape {
            SqlQueryShape::ConstantMaterializedCte if opts.shapes.constant_materialized_cte => (
                CONSTANT_MATERIALIZED_CTE,
                "A MATERIALIZED CTE wraps only bind parameters or constants. Use those expressions directly.",
            ),
            shape if opts.shapes.count_boolean_expression => (
                COUNT_BOOLEAN_EXPRESSION,
                count_message(shape, catalog, file, fact.line, opts.default_search_path)?,
            ),
            _ => return None,
        };
        Some((SqlFactSite::QueryShape(index), finding(file, line_at(fact.line), message, target)))
    })
}
