//! Catalog and syntax evidence for prepared SQL shapes.
mod scalar_types;
pub mod union;
use crate::{CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::statement_facts::{PendingDdl, SqlPossibleTemporary, SqlQueryShape};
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

const BOOLEAN: &str = "COUNT(boolean expression) counts both true and false values. Use COUNT(*) FILTER (WHERE ...) to count true values.";
const UNCERTAIN: &str = "COUNT may include false values. The session search_path could shadow the boolean column. Qualify the table or supply defaultSearchPath and catalog evidence.";

pub fn count_message(
    shape: &SqlQueryShape,
    catalog: Option<&SchemaCatalog>,
    file: &str,
    line: usize,
    default_path: &[String],
) -> Option<&'static str> {
    let SqlQueryShape::CountColumn {
        table,
        column,
        pending_ddl,
        possible_temporary,
    } = shape
    else {
        return matches!(shape, SqlQueryShape::CountBooleanExpression).then_some(BOOLEAN);
    };
    let catalog = catalog?;
    let (table, message) = if possible_temporary.is_none()
        && relation_suffix_key(table) == table
        && (pending_ddl.restored_default || !default_path.is_empty())
    {
        default_input(catalog, table, default_path, pending_ddl)?
    } else {
        (
            count_input(catalog, table, possible_temporary.as_ref())?,
            BOOLEAN,
        )
    };
    if !pending_ddl.direct.is_empty() {
        let parts = no_mistakes_postgres_sql::decoded_parts(&table.name);
        let schema = parts
            .iter()
            .rev()
            .nth(1)
            .map(String::as_str)
            .or(catalog.declared_schema());
        if pending_ddl.direct.iter().any(|(name, owner)| {
            parts.last() == Some(name) && owner.as_deref().zip(schema).is_none_or(|(a, b)| a == b)
        }) {
            return None;
        }
    }
    if pending_ancestor(catalog, table, pending_ddl) {
        return None;
    }
    table
        .columns
        .iter()
        .any(|candidate| {
            candidate.name == *column
                && candidate.type_uncertainty.is_none()
                && candidate.data_type == "boolean"
                && catalog.boolean_type_applies(file, line, &table.name, column)
        })
        .then_some(message)
}

fn default_input<'a>(
    catalog: &'a SchemaCatalog,
    table: &str,
    path: &[String],
    pending: &PendingDdl,
) -> Option<(&'a CatalogTable, &'static str)> {
    for schema in path {
        let name = format!("{}.{table}", relation_part_key(schema));
        if pending.presence.get(&name) == Some(&false) {
            continue;
        }
        if let Some(input) = catalog.bounded_relation(&name) {
            return Some((input, BOOLEAN));
        }
        // A known relation outside the selected catalog still stops lookup.
        if pending.presence.contains_key(&name) || catalog.has_exact_relation(&name) {
            return None;
        }
        match catalog.resolve_before_temp(std::slice::from_ref(schema), table) {
            SearchPathResolution::Temporary => continue,
            SearchPathResolution::Physical(_) => return None,
            SearchPathResolution::Unknown => break,
        }
    }
    let fallback = catalog.bounded_relation(table)?;
    if catalog.declared_schema().is_some_and(|owner| {
        pending
            .presence
            .get(&format!("{}.{table}", relation_part_key(owner)))
            == Some(&false)
    }) {
        return None;
    }
    Some((fallback, UNCERTAIN))
}

fn count_input<'a>(
    catalog: &'a SchemaCatalog,
    table: &str,
    temporary: Option<&SqlPossibleTemporary>,
) -> Option<&'a CatalogTable> {
    let earlier = match temporary {
        Some(temp) if temp.uncertain_lifetime => return None,
        Some(temp) => &temp.earlier_schemas[..],
        None => return catalog.bounded_relation(table),
    };
    let SearchPathResolution::Physical(schema) = catalog.resolve_before_temp(earlier, table) else {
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
fn pending_ancestor(catalog: &SchemaCatalog, table: &CatalogTable, pending: &PendingDdl) -> bool {
    if pending.recursive.is_empty() {
        return false;
    }
    let mut work = vec![table];
    let mut visited = std::collections::BTreeSet::new();
    while let Some(child) = work.pop() {
        let key = if let Some(schema) = catalog.declared_schema() {
            format!(
                "{}.{}",
                relation_part_key(schema),
                relation_suffix_key(&child.name)
            )
        } else {
            child.name.clone()
        };
        let parents = pending
            .parents
            .get(&key)
            .or_else(|| pending.parents.get(&child.name));
        let fallback = child
            .partition_of
            .iter()
            .chain(&child.inherited_from)
            .filter(|_| parents.is_none());
        for name in parents.into_iter().flatten().chain(fallback) {
            if !visited.insert(name) {
                continue;
            }
            let parts = no_mistakes_postgres_sql::decoded_parts(name);
            let schema = match parts.as_slice() {
                [.., owner, _] => Some(owner.as_str()),
                _ => catalog.declared_schema(),
            };
            if pending.recursive.iter().any(|(relation, owner)| {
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
