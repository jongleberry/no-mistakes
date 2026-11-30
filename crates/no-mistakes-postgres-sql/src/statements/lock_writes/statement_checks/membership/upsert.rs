use sqlparser::ast::{OnConflictAction, OnInsert, Statement};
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
