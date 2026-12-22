use super::{matches_shape, report, shape_text, Shape};
use no_mistakes_postgres_engine::{CatalogObjectRef, CatalogTable, SchemaCatalog};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

pub(super) fn collect(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    shapes: &[Shape],
    catalog: &SchemaCatalog,
) {
    for shape in shapes
        .iter()
        .filter(|shape| shape.report_duplicate_column_sets)
    {
        let mut by_columns: BTreeMap<Vec<&str>, Vec<&CatalogTable>> = BTreeMap::new();
        for table in catalog.logical_tables().filter(|table| {
            catalog.skipped().columns(&table.name).is_none()
                && matches_shape(shape, table, catalog)
                && super::partitions::selection(shape, table) == Some(true)
        }) {
            let mut names: Vec<_> = table
                .columns
                .iter()
                .map(|column| column.name.as_str())
                .collect();
            names.sort_unstable();
            by_columns.entry(names).or_default().push(table);
        }
        for tables in by_columns.values_mut().filter(|tables| tables.len() > 1) {
            tables.sort_unstable_by(|left, right| left.name.cmp(&right.name));
            for (index, table) in tables.iter().enumerate() {
                let peer = &tables[usize::from(index == 0)].name;
                findings.push(report(
                    path,
                    &CatalogObjectRef::Table(table.name.clone()),
                    &shape_text(
                        shape,
                        &format!(
                            "shares its column names with {peer}; consolidate the tables or record an exception"
                        ),
                    ),
                ));
            }
        }
    }
}
