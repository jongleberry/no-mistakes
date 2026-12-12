use super::{Category, SchemaCatalog};
use crate::catalog::CatalogCoverage;

impl SchemaCatalog {
    pub fn shape_category_known(&self, table: &str, category: Category) -> bool {
        !self
            .locations
            .shape
            .unknown
            .get(table)
            .is_some_and(|categories| categories.contains(&category))
    }

    pub fn shape_inventory_complete(&self, category: Category) -> bool {
        !self.locations.shape.incomplete.contains(&category)
    }

    pub fn can_audit_relation_names(&self) -> bool {
        self.coverage == CatalogCoverage::Complete || self.locations.shape.complete_before_type_gaps
    }

    pub fn can_audit_table_names(&self) -> bool {
        self.relation_coverage == CatalogCoverage::Complete || self.table_names_proven
    }

    pub fn can_audit_shape_inventory_allowances(&self) -> bool {
        self.migration_anchor().is_none() || self.can_audit_relation_names()
    }

    pub fn can_audit_shape_allowances(&self) -> bool {
        self.migration_anchor().is_none() || self.coverage == CatalogCoverage::Complete
    }

    /// Whether replay has complete relation facts for allowances independent of enum facts.
    pub fn can_audit_relation_allowances(&self) -> bool {
        self.migration_anchor().is_none() || self.relation_coverage == CatalogCoverage::Complete
    }

    /// Whether column types and relation shape can prove that a column allowance is unused.
    pub fn can_audit_column_allowances(&self) -> bool {
        self.can_audit_shape_allowances() || self.column_allowances_proven
    }
}
