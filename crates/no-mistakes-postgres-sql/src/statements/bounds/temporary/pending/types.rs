pub(super) fn boolean_type(ty: &sqlparser::ast::DataType) -> Option<bool> {
    use sqlparser::ast::DataType;
    use DataType::{Bool, Boolean, Custom};
    (!matches!(ty, Custom(..))).then_some(matches!(ty, Boolean | Bool))
}

/// Only a single source can supply an unambiguous inherited column.
pub(super) fn copied_columns(
    table: &sqlparser::ast::CreateTable,
) -> Option<crate::statement_facts::ColumnAction> {
    use crate::{idents::object_name_identity, statement_facts::ColumnAction::*};
    use sqlparser::ast::CreateTableLikeKind::{Parenthesized, Plain};
    if let Some(Parenthesized(like) | Plain(like)) = &table.like {
        return Some(Like(object_name_identity(&like.name)));
    }
    if let Some([parent]) = table.inherits.as_deref() {
        return Some(Inherited(object_name_identity(parent)));
    }
    (table.inherits.is_some()
        || table.partition_of.is_some()
        || table.query.is_some()
        || table.clone.is_some())
    .then_some(CopiedColumns)
}
