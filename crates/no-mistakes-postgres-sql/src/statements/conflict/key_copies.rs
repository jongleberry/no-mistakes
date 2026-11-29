use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Assignment, AssignmentTarget, ConflictTarget, Expr, ObjectName, OnConflict};

pub(in crate::statements) fn copies_conflict_keys_only(
    conflict: &OnConflict,
    assignments: &[Assignment],
) -> bool {
    let Some(ConflictTarget::Columns { columns, .. }) = &conflict.conflict_target else {
        return false;
    };
    let keys: Vec<_> = columns.iter().map(ident_key).collect();
    let matches_column = |target: &ObjectName, value: &Expr| {
        let [target] = target.0.as_slice() else {
            return false;
        };
        let Some(target) = target.as_ident() else {
            return false;
        };
        let Expr::CompoundIdentifier(parts) = unwrap_expr(value) else {
            return false;
        };
        let [qualifier, source] = parts.as_slice() else {
            return false;
        };
        let target = ident_key(target);
        ident_key(qualifier) == "excluded" && target == ident_key(source) && keys.contains(&target)
    };
    !assignments.is_empty()
        && assignments
            .iter()
            .all(|assignment| match &assignment.target {
                AssignmentTarget::ColumnName(target) => matches_column(target, &assignment.value),
                AssignmentTarget::Tuple(targets) => {
                    super::super::row_values::all_pairs(targets, &assignment.value, &matches_column)
                }
            })
}
