use crate::catalog::checks::{escape_controls, Reports};
use crate::CatalogObjectRef;
use crate::SchemaCoverageCategory as Category;

pub fn is_shape_rule(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-array-columns"
            | "postgres-catalog-counts"
            | "postgres-column-check-constraints"
            | "postgres-column-naming"
            | "postgres-finite-text-columns"
            | "postgres-key-column-types"
            | "postgres-object-naming"
            | "postgres-polymorphic-target"
            | "postgres-relational-storage"
            | "postgres-required-comments"
            | "postgres-status-with-lifecycle-timestamps"
            | "postgres-table-shape"
    )
}

/// The coverage categories each shape rule's scan actually consumes. Strict
/// replay gap selection and the incomplete-evidence warning share this mapping
/// so a gap in evidence the rule never reads cannot fail or skip it.
pub fn consumed_categories(
    rule: &str,
    foreign_keys: bool,
    comments: impl FnOnce() -> &'static [Category],
) -> &'static [Category] {
    match rule {
        "postgres-array-columns" => &[Category::Columns, Category::Partitions],
        "postgres-column-naming" if !foreign_keys => &[Category::Columns, Category::Partitions],
        "postgres-key-column-types" => {
            &[Category::Columns, Category::Constraints, Category::Indexes]
        }
        "postgres-required-comments" => comments(),
        "postgres-status-with-lifecycle-timestamps" => &[Category::Columns, Category::Partitions],
        "postgres-object-naming" => &[
            Category::Columns,
            Category::Partitions,
            Category::Indexes,
            Category::Triggers,
        ],
        "postgres-table-shape" | "postgres-catalog-counts" => &[
            Category::Columns,
            Category::Constraints,
            Category::Partitions,
            Category::Indexes,
            Category::Triggers,
        ],
        _ => &[
            Category::Columns,
            Category::Constraints,
            Category::Partitions,
        ],
    }
}

pub fn view_evidence(reports: &mut Reports, catalog: &crate::SchemaCatalog, rule: &str) {
    if rule != "postgres-materialized-view-shape" || !catalog.from_migrations() {
        return;
    }
    for view in catalog.views().filter(|view| view.materialized) {
        let missing = match (view.definition.is_empty(), view.indexes.is_none()) {
            (true, true) => "definition and index inventory",
            (true, false) => "definition",
            (false, true) => "index inventory",
            (false, false) => continue,
        };
        let object = CatalogObjectRef::MaterializedView(view.name.clone());
        let location = catalog
            .migration_location(&object)
            .map(|site| format!(" at {}:{}", site.file, site.line))
            .unwrap_or_default();
        let detail = catalog
            .migration_view_definition_gap(&view.name)
            .filter(|_| view.definition.is_empty())
            .map(|gap| format!(" ({gap})"))
            .unwrap_or_default();
        reports.warnings.insert(escape_controls(&format!(
            "postgres-materialized-view-shape: {object}{location} has no proven {missing}{detail}; supply a complete schema catalog or a live database to check it"
        )));
    }
}

// LIKE copies column evidence, never a table comment. Ordering rows may
// complete column inventory but they cannot establish either comment.
pub fn comment_categories(table: bool, column: bool, views: bool) -> &'static [Category] {
    use Category::{ColumnComments, Columns, Partitions, TableComments};
    match (table, column) {
        (true, true) => &[Partitions, Columns, TableComments, ColumnComments],
        (false, true) => &[Partitions, Columns, ColumnComments],
        // Conditional view creation and moves are recorded against the
        // projected output inventory. Keep those gaps for view consumers.
        (true, false) if views => &[Partitions, Columns, TableComments],

        (true, false) => &[Partitions, TableComments],
        (false, false) => &[Partitions, Columns],
    }
}

#[cfg(test)]
mod tests;
