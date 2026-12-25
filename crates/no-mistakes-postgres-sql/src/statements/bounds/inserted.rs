//! Name columns returned from `INSERT ... VALUES (...) RETURNING`.
use super::query::caller_value;
use super::returning::{name_returning, returning_name};
use crate::statements::{SqlBoundItemKind, SqlBoundOutput, SqlBoundQuery};
use sqlparser::ast::{Query, SelectItem, SetExpr};

pub(super) fn name(
    query: &mut SqlBoundQuery,
    source: &Query,
    returning: &[SelectItem],
    positions: super::super::value::PlaceholderPositions<'_>,
) {
    forget_columns(query);
    if query.outputs.len() == returning.len() {
        name_returning(query, returning);
        return;
    }
    let SetExpr::Values(values) = source.body.as_ref() else {
        return;
    };
    let Some(width) = values.rows.first().map(|row| row.content.len()) else {
        return;
    };
    if width != returning.len() || values.rows.iter().any(|row| row.content.len() != width) {
        return;
    }
    if !query.outputs.is_empty() {
        return;
    }
    query.outputs = (0..width)
        .map(|index| SqlBoundOutput {
            name: returning_name(&returning[index]),
            caller_sized: values
                .rows
                .iter()
                .all(|row| caller_value(&row.content[index], positions)),
            scalar: false,
            source_column: None,
            array_aggregate_column: None,
            constant_null: false,
            recursive_domain: false,
        })
        .collect();
}

/// `RETURNING` names columns of the target. The source fills them by position in the column
/// list of the `INSERT`, so no output of the source, or of its arms, is known to be one.
fn forget_columns(query: &mut SqlBoundQuery) {
    query.item_columns = false;
    for output in &mut query.outputs {
        output.source_column = None;
        output.constant_null = false;
        output.recursive_domain = false;
    }
    for item in &mut query.items {
        if let (true, SqlBoundItemKind::Query(arm)) = (item.set_operation_arm, &mut item.kind) {
            forget_columns(arm);
        }
    }
}
