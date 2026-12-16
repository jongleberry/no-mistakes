use super::options::{table_covered, DynamodbAccessSafetyOptions};
use crate::facts::{DynamoOpKind, DynamoOperationFact};
use crate::schema::DynamoSchema;

pub(super) fn unresolved_input(
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
) -> Option<&'static str> {
    let table = fact.table.known();
    let covered = |tables: &[String], exclude: &[String]| {
        table.map_or_else(
            || {
                fact.possible_tables.is_empty()
                    || fact
                        .possible_tables
                        .iter()
                        .any(|t| table_covered(t, tables, exclude))
            },
            |t| table_covered(t, tables, exclude),
        )
    };
    let item_policy = fact.operation.is_single_keyed()
        && (options
            .tenant_key
            .as_ref()
            .is_some_and(|p| covered(&p.tables, &p.exclude_tables))
            || (fact.operation == DynamoOpKind::PutItem
                && options
                    .ttl
                    .as_ref()
                    .is_some_and(|p| covered(&p.tables, &p.exclude_tables))));
    let query = matches!(
        fact.operation,
        DynamoOpKind::Query | DynamoOpKind::PaginateQuery
    );
    let schema_check = (query || fact.index_name_specified || fact.index_name_uncertain)
        && schema.is_some_and(|s| {
            table.map_or_else(
                || {
                    !s.tables.is_empty()
                        && (fact.possible_tables.is_empty()
                            || fact
                                .possible_tables
                                .iter()
                                .any(|t| s.tables.contains_key(t)))
                },
                |t| s.tables.contains_key(t),
            )
        });
    if table.is_none() && (item_policy || schema_check) {
        return Some("table name");
    }
    if item_policy && fact.written_attributes.known().is_none() {
        return Some("item or key attributes");
    }
    if schema_check && query && fact.key_condition_expression.known().is_none() {
        return Some("key condition expression");
    }
    if schema_check
        && (fact.index_name_uncertain
            || (fact.index_name_specified && fact.index_name.known().is_none()))
    {
        return Some("index name");
    }
    None
}
