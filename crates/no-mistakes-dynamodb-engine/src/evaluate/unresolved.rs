use super::options::{table_covered, DynamodbAccessSafetyOptions};
use crate::facts::{DynamoOpKind, DynamoOperationFact};
use crate::schema::{DynamoIndexKind, DynamoSchema};

pub(super) fn unresolved_gsi_consistency(
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
) -> bool {
    reads_index(fact.operation)
        && fact.consistent_read_uncertain
        && matches!(
            schema.and_then(|s| s.resolve_index(fact.table.known()?, fact.index_name.known()?)),
            Some((DynamoIndexKind::Gsi, _))
        )
}

pub(super) fn unresolved_input(
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
) -> Option<&'static str> {
    // The caller supplies none of the inputs; the call itself answers for them.
    if fact.judged_at_definition {
        return None;
    }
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
    let schema_check = reads_index(fact.operation)
        && (query || fact.index_name_specified || fact.index_name_uncertain)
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
    if schema_check && query {
        let Some(condition) = fact.key_condition_expression.known() else {
            return Some("key condition expression");
        };
        if fact.expression_attribute_names_uncertain
            && crate::key_condition::has_unresolved_alias(
                condition,
                &fact.expression_attribute_names,
            )
        {
            return Some("key condition attribute alias");
        }
    }
    if schema_check
        && (fact.index_name_uncertain
            || (fact.index_name_specified && fact.index_name.known().is_none()))
    {
        return Some("index name");
    }
    None
}

fn reads_index(operation: DynamoOpKind) -> bool {
    matches!(
        operation,
        DynamoOpKind::Query
            | DynamoOpKind::PaginateQuery
            | DynamoOpKind::Scan
            | DynamoOpKind::PaginateScan
    )
}
