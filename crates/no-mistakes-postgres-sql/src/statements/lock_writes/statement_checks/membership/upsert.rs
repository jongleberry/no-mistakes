use sqlparser::ast::{
    Delete, FromTable, JoinConstraint, JoinOperator, OnConflictAction, OnInsert, Statement,
    TableFactor, TableWithJoins, Update, UpdateTableFromKind,
};
use std::collections::BTreeMap;

pub(in super::super) fn check_upsert(
    statement: &Statement,
    ctes: &BTreeMap<String, super::super::VisibleCte<'_>>,
    out: &mut Vec<super::super::StatementLockCheck>,
) {
    let Statement::Insert(insert) = statement else {
        return;
    };
    let Some(OnInsert::OnConflict(conflict)) = &insert.on else {
        return;
    };
    let OnConflictAction::DoUpdate(update) = &conflict.action else {
        return;
    };
    if let Some(selection) = &update.selection {
        super::check_guard(selection, ctes, out);
    }
}

pub(in super::super) fn check_update_joins(
    update: &Update,
    ctes: &BTreeMap<String, super::super::VisibleCte<'_>>,
    out: &mut Vec<super::super::StatementLockCheck>,
) {
    check_table_joins(&update.table, ctes, out);
    if let Some(UpdateTableFromKind::AfterSet(tables) | UpdateTableFromKind::BeforeSet(tables)) =
        &update.from
    {
        for table in tables {
            check_table_joins(table, ctes, out);
        }
    }
}

pub(in super::super) fn check_delete_joins(
    delete: &Delete,
    ctes: &BTreeMap<String, super::super::VisibleCte<'_>>,
    out: &mut Vec<super::super::StatementLockCheck>,
) {
    let (FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables)) = &delete.from;
    for table in tables.iter().chain(delete.using.iter().flatten()) {
        check_table_joins(table, ctes, out);
    }
}

fn check_table_joins(
    table: &TableWithJoins,
    ctes: &BTreeMap<String, super::super::VisibleCte<'_>>,
    out: &mut Vec<super::super::StatementLockCheck>,
) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &table.relation
    {
        check_table_joins(table_with_joins, ctes, out);
    }
    for join in &table.joins {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &join.relation
        {
            check_table_joins(table_with_joins, ctes, out);
        }
        if let JoinOperator::Join(JoinConstraint::On(expr))
        | JoinOperator::Inner(JoinConstraint::On(expr))
        | JoinOperator::Left(JoinConstraint::On(expr))
        | JoinOperator::LeftOuter(JoinConstraint::On(expr))
        | JoinOperator::Right(JoinConstraint::On(expr))
        | JoinOperator::RightOuter(JoinConstraint::On(expr))
        | JoinOperator::FullOuter(JoinConstraint::On(expr)) = &join.join_operator
        {
            super::check_guard(expr, ctes, out);
        }
    }
}
