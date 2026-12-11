use super::{SchemaCatalog, SchemaProvenance};
use std::collections::BTreeMap;

pub(in crate::catalog) type UnknownColumnTypes = BTreeMap<String, BTreeMap<String, ColumnTypeGap>>;

#[derive(Debug, Clone)]
pub(in crate::catalog) struct ColumnTypeGap {
    pub(in crate::catalog) origin: SchemaProvenance,
    pub(in crate::catalog) comment_known: bool,
}

impl SchemaCatalog {
    pub(in crate::catalog) fn with_unknown_column_types(
        mut self,
        unknown_types: UnknownColumnTypes,
    ) -> Self {
        if !unknown_types.is_empty() {
            self.locations.shape.complete_before_type_gaps =
                self.coverage == crate::catalog::CatalogCoverage::Complete;
            self.coverage = crate::catalog::CatalogCoverage::Partial;
        }
        self.locations.shape.unknown_types = unknown_types;
        self
    }

    fn shape_column_gap(&self, table: &str, column: &str) -> Option<&ColumnTypeGap> {
        self.locations.shape.unknown_types.get(table)?.get(column)
    }

    pub fn shape_column_domain_type(&self, table: &str, column: &str) -> Option<&str> {
        self.locations
            .shape
            .domain_types
            .get(table)?
            .get(column)
            .map(String::as_str)
    }

    pub fn shape_column_type_known(&self, table: &str, column: &str) -> bool {
        self.unknown_shape_column_type(table, column).is_none()
    }

    pub fn unknown_shape_column_type(
        &self,
        table: &str,
        column: &str,
    ) -> Option<&SchemaProvenance> {
        self.shape_column_gap(table, column).map(|gap| &gap.origin)
    }

    pub fn shape_column_comment_known(&self, table: &str, column: &str) -> bool {
        self.shape_column_gap(table, column)
            .is_none_or(|gap| gap.comment_known)
    }

    pub fn first_unknown_shape_column_type(&self) -> Option<&SchemaProvenance> {
        self.column_type_gaps().map(|gap| &gap.origin).min()
    }

    pub fn unknown_shape_column_comment(
        &self,
        table: &str,
        column: &str,
    ) -> Option<&SchemaProvenance> {
        self.shape_column_gap(table, column)
            .filter(|gap| !gap.comment_known)
            .map(|gap| &gap.origin)
    }

    fn column_type_gaps(&self) -> impl Iterator<Item = &ColumnTypeGap> {
        self.locations
            .shape
            .unknown_types
            .values()
            .flat_map(BTreeMap::values)
    }
}
