use super::{scan::finding, BannedShapes, CONSTANT_MATERIALIZED_CTE, COUNT_BOOLEAN_EXPRESSION};
use crate::codebase::postgres::{
    statements::SqlFactSite, CatalogTable, SchemaCatalog, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::statement_facts::{SqlPossibleTemporary, SqlQueryShape};
use no_mistakes_postgres_sql::SearchPathResolution;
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
            shape if shapes.count_boolean_expression && boolean_count(shape, catalog, file, fact.line) => (
                COUNT_BOOLEAN_EXPRESSION,
                "COUNT(boolean expression) counts both true and false values. Use COUNT(*) FILTER (WHERE ...) to count true values.",
            ),
            _ => return None,
        };
        Some((SqlFactSite::QueryShape(index), finding(file, line_at(fact.line), message, target)))
    })
}

fn boolean_count(
    shape: &SqlQueryShape,
    catalog: Option<&SchemaCatalog>,
    file: &str,
    line: usize,
) -> bool {
    match shape {
        SqlQueryShape::CountBooleanExpression => true,
        SqlQueryShape::CountColumn {
            table,
            column,
            pending_ddl,
            possible_temporary,
        } => catalog.is_some_and(|catalog| {
            let Some(table) = count_input(catalog, table, possible_temporary.as_ref()) else {
                return false;
            };
            if pending_ancestor(catalog, table, pending_ddl) {
                return false;
            }
            table.columns.iter().any(|candidate| {
                candidate.name == *column
                    && candidate.type_uncertainty.is_none()
                    && candidate.data_type == "boolean"
                    && catalog.boolean_type_applies(file, line, &table.name, column)
            })
        }),
        SqlQueryShape::ConstantMaterializedCte => false,
    }
}

fn count_input<'a>(
    catalog: &'a SchemaCatalog,
    table: &str,
    temporary: Option<&SqlPossibleTemporary>,
) -> Option<&'a CatalogTable> {
    let Some(temporary) = temporary else {
        return catalog.bounded_relation(table);
    };
    if temporary.uncertain_lifetime {
        return None;
    }
    let SearchPathResolution::Physical(schema) =
        catalog.resolve_before_temp(&temporary.earlier_schemas, table)
    else {
        return None;
    };
    // Only the relation proved to precede pg_temp can supply the argument's type.
    let name = format!(
        "{}.{}",
        relation_part_key(&schema),
        relation_suffix_key(table)
    );
    catalog.bounded_relation(&name)
}

/// Recursive ALTER can reach a differently named or cross-schema child.
/// Visit each catalog relation at most once, including diamond inheritance.
fn pending_ancestor(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    pending: &no_mistakes_postgres_sql::statement_facts::PendingDdl,
) -> bool {
    if pending.is_empty() {
        return false;
    }
    let mut work = vec![table];
    let mut visited = std::collections::BTreeSet::new();
    while let Some(child) = work.pop() {
        for name in child.partition_of.iter().chain(&child.inherited_from) {
            if !visited.insert(name) {
                continue;
            }
            let parts = no_mistakes_postgres_sql::decoded_parts(name);
            let schema = match parts.as_slice() {
                [.., owner, _] => Some(owner.as_str()),
                _ => catalog.declared_schema(),
            };
            if pending.iter().any(|(relation, owner)| {
                parts.last() == Some(relation)
                    && owner.as_deref().zip(schema).is_none_or(|(a, b)| a == b)
            }) {
                return true;
            }
            if let Some(parent) = catalog.bounded_relation(name) {
                work.push(parent);
            }
        }
    }
    false
}
