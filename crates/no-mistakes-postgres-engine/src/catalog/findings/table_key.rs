use super::CatalogObjectRef;
use crate::catalog::names::normalize_table_name;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TableKey {
    table: String,
    column: Option<String>,
}

impl TableKey {
    pub(super) fn parse(object: &str) -> Option<Self> {
        if !object.starts_with("table:") && !object.starts_with("column:") {
            return None;
        }
        Self::from_object(object.parse().ok()?)
    }

    pub(super) fn from_object(object: CatalogObjectRef) -> Option<Self> {
        match object {
            CatalogObjectRef::Table(table) => Some(Self {
                table: normalize_table_name(&table),
                column: None,
            }),
            CatalogObjectRef::Column { table, column } => Some(Self {
                table: normalize_table_name(&table),
                column: Some(column),
            }),
            _ => None,
        }
    }
}
