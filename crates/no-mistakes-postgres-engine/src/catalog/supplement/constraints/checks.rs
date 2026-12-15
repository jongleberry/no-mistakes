use super::{membership, split_check_definition, SchemaRelation, SnapshotTable};
use crate::catalog::normalize_expression;

pub(super) fn check_matches(
    left: &str,
    right: &str,
    relation: &SchemaRelation,
    candidate: &SnapshotTable,
    same_path: bool,
) -> bool {
    let (left_expr, left_no_inherit) = split_check_definition(left);
    let (right_expr, right_no_inherit) = split_check_definition(right);
    if left_no_inherit != right_no_inherit {
        return false;
    }
    normalize_expression(left_expr) == normalize_expression(right_expr)
        || (relation.coverage.columns.is_proven()
            && membership::matches(
                left_expr,
                right_expr,
                candidate.visible_varchar_comparison,
                same_path,
                |name| {
                    let migration = relation.columns.iter().find(|column| column.name == name)?;
                    let catalog = candidate.columns.as_ref()?.get(name)?;
                    super::super::columns::equivalent_type(&migration.data_type, &catalog.data_type)
                        .then_some(migration.data_type.as_str())
                },
            ))
}
