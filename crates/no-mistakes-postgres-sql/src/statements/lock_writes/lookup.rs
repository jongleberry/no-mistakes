use super::{helpers, PlaceholderPositions, RowAccess};
use crate::idents::{ident_key, object_name_identity, unwrap_expr};
use sqlparser::ast::{
    ConflictTarget, Expr, GroupByExpr, Insert, OnConflict, OnConflictAction, OnInsert, Query,
    SelectItem, SetExpr, Statement, TableObject, Value,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupStep {
    pub insert: bool,
    pub row: RowAccess,
}

pub(crate) fn project(
    statements: &[Statement],
    positions: PlaceholderPositions<'_>,
    enabled: bool,
) -> Option<LookupStep> {
    if !enabled {
        return None;
    }
    match statements {
        [Statement::Insert(insert)] => insertion(insert, positions),
        [Statement::Query(query)] => read(query, positions),
        _ => None,
    }
}

fn insertion(insert: &Insert, positions: PlaceholderPositions<'_>) -> Option<LookupStep> {
    let Some(OnInsert::OnConflict(OnConflict {
        conflict_target:
            Some(ConflictTarget::Columns {
                columns,
                predicate: None,
            }),
        action: OnConflictAction::DoNothing,
    })) = &insert.on
    else {
        return None;
    };
    let [column] = columns.as_slice() else {
        return None;
    };
    let TableObject::TableName(relation) = &insert.table else {
        return None;
    };
    if helpers::generated_name(relation, positions)
        || helpers::generated(column, positions)
        || insert.overriding.is_some()
        || !returns_id(insert.returning.as_deref()?)
    {
        return None;
    }
    let column = ident_key(column);
    let value_index = insert.columns.iter().position(|entry| {
        matches!(entry.0.as_slice(), [part] if part.as_ident()
                .is_some_and(|ident| ident_key(ident) == column))
    })?;
    let query = insert.source.as_deref()?;
    let SetExpr::Values(values) = query.body.as_ref() else {
        return None;
    };
    let [values] = values.rows.as_slice() else {
        return None;
    };
    let value = unwrap_expr(values.get(value_index)?);
    if matches!(value, Expr::Cast { .. })
        || matches!(value, Expr::Value(value) if matches!(value.value, Value::Null))
    {
        return None;
    }
    let (key, recovered_key) = helpers::bound(value, positions)?;
    Some(LookupStep {
        insert: true,
        row: RowAccess {
            relation: Some(object_name_identity(relation)),
            key: key.map(|key| (column.clone(), key)),
            recovered_key: recovered_key.map(|key| (column, key)),
            key_identity_unproven: false,
            has_predicate: false,
            only: false,
        },
    })
}

fn read(query: &Query, positions: PlaceholderPositions<'_>) -> Option<LookupStep> {
    if query.with.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
        || !query.locks.is_empty()
    {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [table] = select.from.as_slice() else {
        return None;
    };
    if !table.joins.is_empty()
        || select.selection.is_none()
        || select.into.is_some()
        || select.having.is_some()
        || !matches!(&select.group_by, GroupByExpr::Expressions(items, modifiers) if items.is_empty() && modifiers.is_empty())
        || !returns_id(&select.projection)
    {
        return None;
    }
    let row = helpers::access(&table.relation, select.selection.as_ref(), positions);
    (row.relation.is_some()
        && !row.key_identity_unproven
        && !row.only
        && (row.key.is_some() || row.recovered_key.is_some()))
    .then_some(LookupStep { insert: false, row })
}

fn returns_id(items: &[SelectItem]) -> bool {
    let [SelectItem::UnnamedExpr(expr)] = items else {
        return false;
    };
    matches!(unwrap_expr(expr), Expr::Identifier(ident) if ident_key(ident) == "id")
}
