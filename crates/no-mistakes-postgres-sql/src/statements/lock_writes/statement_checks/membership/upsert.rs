use sqlparser::ast::{
    FromTable, JoinConstraint, JoinOperator, OnConflictAction, OnInsert, Statement, TableFactor,
    TableWithJoins, UpdateTableFromKind,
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

pub(in super::super) fn check_write_joins(
    statement: &Statement,
    ctes: &BTreeMap<String, super::super::VisibleCte<'_>>,
    out: &mut Vec<super::super::StatementLockCheck>,
) {
    match statement {
        Statement::Update(update) => {
            check_table_joins(&update.table, ctes, out);
            if let Some(
                UpdateTableFromKind::AfterSet(tables) | UpdateTableFromKind::BeforeSet(tables),
            ) = &update.from
            {
                for table in tables {
                    check_table_joins(table, ctes, out);
                }
            }
        }
        Statement::Delete(delete) => {
            let (FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables)) =
                &delete.from;
            for table in tables.iter().chain(delete.using.iter().flatten()) {
                check_table_joins(table, ctes, out);
            }
        }
        _ => {}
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
