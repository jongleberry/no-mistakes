pub(super) fn boolean_type(ty: &sqlparser::ast::DataType) -> Option<bool> {
    use sqlparser::ast::DataType;
    use DataType::{Bool, Boolean, Custom};
    (!matches!(ty, Custom(..))).then_some(matches!(ty, Boolean | Bool))
}

/// Explicit column declarations alone cannot establish absence on these tables.
pub(super) fn copied_columns(table: &sqlparser::ast::CreateTable) -> bool {
    table.like.is_some()
        || table.inherits.is_some()
        || table.partition_of.is_some()
        || table.query.is_some()
        || table.clone.is_some()
}
