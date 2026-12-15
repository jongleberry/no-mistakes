//! Catalog and syntax evidence for prepared SQL shapes.
mod scalar_types;
pub mod union;
use crate::{CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::statement_facts::{SqlPossibleTemporary, SqlQueryShape};
use no_mistakes_postgres_sql::SearchPathResolution;
use no_mistakes_postgres_sql::{idents::unwrap_expr, parse_postgres_expression};
pub use scalar_types::non_row_type;
/// A conjunct as the statement pass renders it, so `a=1` and `a = 1` compare equal.
pub fn normalized_predicate(text: &str) -> String {
    let rendered = parse_postgres_expression(text)
        .map(|expression| unwrap_expr(&expression).to_string())
        .unwrap_or_else(|| text.to_string());
    no_mistakes_postgres_sql::predicate_normalization::normalize(&rendered)
}

pub fn boolean_count(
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
