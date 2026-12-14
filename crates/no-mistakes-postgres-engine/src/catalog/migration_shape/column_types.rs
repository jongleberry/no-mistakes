use super::{SchemaCatalog, SchemaProvenance};
use std::collections::BTreeMap;

pub(in crate::catalog) type UnknownColumnTypes = BTreeMap<String, BTreeMap<String, ColumnTypeGap>>;

#[derive(Debug, Clone)]
pub(in crate::catalog) struct ColumnTypeGap {
    pub(in crate::catalog) origin: SchemaProvenance,
    pub(in crate::catalog) comment_known: bool,
}

#[derive(Debug, Clone)]
pub(super) struct ReplayType {
    domain: Option<String>,
    storage: Option<String>,
    gap: Option<SchemaProvenance>,
}

impl super::MigrationLocations {
    pub(super) fn record_type(
        &mut self,
        state: &super::SchemaState,
        table: &str,
        column: &no_mistakes_postgres_sql::SchemaColumn,
    ) {
        if column.domain_type.is_none() && column.type_uncertainty.is_none() {
            return;
        }
        let domain = column.domain_type.clone();
        let storage = domain
            .as_deref()
            .and_then(|name| state.domain_storage_type(name));
        let evidence = ReplayType {
            storage: storage.map(str::to_owned),
            domain,
            gap: column
                .type_uncertainty
                .as_ref()
                .map(|gap| gap.origin.clone()),
        };
        self.column_types
            .entry(table.to_owned())
            .or_default()
            .insert(column.name.clone(), evidence);
    }

    pub(super) fn record_uncertain_comments(
        &mut self,
        table: &str,
        relation: &no_mistakes_postgres_sql::SchemaRelation,
    ) {
        if relation.comment_uncertain {
            self.uncertain_relation_comments.insert(table.to_owned());
        }
        for column in &relation.columns {
            if column.comment_uncertain.is_some() {
                self.uncertain_comments
                    .entry(table.to_owned())
                    .or_default()
                    .insert(column.name.clone());
            }
        }
    }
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

    fn replay_type(&self, table: &str, column: &str) -> Option<&ReplayType> {
        self.locations.shape.column_types.get(table)?.get(column)
    }

    pub fn shape_column_domain_type(&self, table: &str, column: &str) -> Option<&str> {
        self.replay_type(table, column)?.domain.as_deref()
    }

    pub fn shape_domain_storage(&self, table: &str, column: &str) -> Option<&str> {
        self.replay_type(table, column)?.storage.as_deref()
    }

    /// A supplement may confirm a declared name without identifying its storage.
    pub fn unresolved_storage<'a>(
        &'a self,
        table: &str,
        column: &'a crate::catalog::CatalogColumn,
    ) -> Option<&'a SchemaProvenance> {
        if let Some(gap) = &column.type_uncertainty {
            return Some(&gap.origin);
        }
        let gap = self.replay_type(table, &column.name)?.gap.as_ref()?;
        let ty = &column.data_type;
        if no_mistakes_postgres_sql::schema_state::is_builtin_format_type(ty)
            || self.enum_type(ty).is_some()
        {
            return None;
        }
        Some(gap)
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

    pub fn shape_relation_comment_known(&self, table: &str) -> bool {
        self.shape_category_known(table, super::Category::TableComments)
            && !self
                .locations
                .shape
                .uncertain_relation_comments
                .contains(table)
    }

    pub fn shape_column_comment_known(&self, table: &str, column: &str) -> bool {
        !self
            .locations
            .shape
            .uncertain_comments
            .get(table)
            .is_some_and(|names| names.contains(column))
            && self
                .shape_column_gap(table, column)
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
