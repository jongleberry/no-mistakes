//! Catalog and syntax evidence for prepared SQL shapes.
mod binding;
mod scalar_types;
pub mod union;
use crate::{CatalogTable, SchemaCatalog};
mod default_path;
mod pending;
use default_path::default_input;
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
    if relation_suffix_key(table) != table
        && pending_ddl.presence.get(table)
            == Some(&no_mistakes_postgres_sql::statement_facts::SqlRelationPresence::Absent)
        && default_path::replacement_view(catalog, pending_ddl, default_path, table) == Some(true)
    {
        return None;
    }
    let read_name = table;
    let (table, message) = if possible_temporary.is_none()
        && relation_suffix_key(table) == table
        && (pending_ddl.restored_default || !default_path.is_empty())
    {
        default_input(catalog, table, default_path, pending_ddl)?
    } else {
        (
            std::borrow::Cow::Borrowed(count_input(
                catalog,
                table,
                possible_temporary.as_ref(),
                pending_ddl,
                default_path,
            )?),
            BOOLEAN,
        )
    };
    use pending::ColumnType;
    const PENDING: &str = "COUNT may include false values. Pending DDL leaves the column type uncertain at this statement. Verify the type before counting.";
    // A shadow outside the modeled schema has no replayed columns. Its
    // earlier committed declarations are still the best available evidence.
    let shadow = matches!(table, std::borrow::Cow::Owned(_));
    let (column, message) = match pending::last_change(
        catalog,
        &table,
        read_name,
        column,
        pending_ddl,
        default_path,
        !shadow && catalog.replayed_file(file),
    ) {
        Some(ColumnType::Known(boolean)) => return boolean.then_some(message),
        Some(ColumnType::PossibleBoolean) => return Some(PENDING),
        Some(ColumnType::Unknown(source)) => (source.unwrap_or(column), PENDING),
        Some(ColumnType::Source(source)) => (source, message),
        None => (column.as_str(), message),
    };
    if shadow {
        return Some("COUNT may include false values. The first matching relation on the search path has no proven column type. Qualify the table or supply column types for that relation.");
    }
    table
        .columns
        .iter()
        .any(|candidate| {
            candidate.name == column
                && candidate.type_uncertainty.is_none()
                && candidate.data_type == "boolean"
                && catalog.boolean_type_applies(file, line, &table.name, column)
        })
        .then_some(message)
}

fn count_input<'a>(
    catalog: &'a SchemaCatalog,
    table: &str,
    temporary: Option<&SqlPossibleTemporary>,
    pending: &PendingDdl,
    defaults: &[String],
) -> Option<&'a CatalogTable> {
    let mut configured;
    let earlier = match temporary {
        Some(temp) if temp.uncertain_lifetime => return None,
        Some(_) if pending.implicit_path && relation_suffix_key(table) == table => {
            let index = defaults.iter().position(|schema| schema == "pg_temp")?;
            configured = defaults[..index].to_vec();
            if !defaults.iter().any(|schema| schema == "pg_catalog") {
                configured.insert(0, "pg_catalog".into());
            }
            configured.retain(|schema| {
                let key = format!("{}.{table}", relation_part_key(schema));
                pending.presence.get(&key)
                    != Some(&no_mistakes_postgres_sql::statement_facts::SqlRelationPresence::Absent)
            });
            &configured[..]
        }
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
