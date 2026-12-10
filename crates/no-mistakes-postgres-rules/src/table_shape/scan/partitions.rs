use super::{report, shape_text, CatalogObjectRef, CatalogTable, RuleFinding, Shape};
use no_mistakes_postgres_engine::PartitionStrategy;

pub(super) fn matches(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    shape: &Shape,
    table: &CatalogTable,
    object: &CatalogObjectRef,
) -> bool {
    match selection(shape, table) {
        Some(value) => value,
        None => {
            findings.push(report(
                path,
                object,
                &shape_text(
                    shape,
                    "partition coverage unavailable; regenerate the catalog to include defaultOnly",
                ),
            ));
            false
        }
    }
}

pub(super) fn selection(shape: &Shape, table: &CatalogTable) -> Option<bool> {
    if !shape.match_default_only_range_partition {
        return Some(true);
    }
    match &table.partition_key {
        Some(key) if key.strategy == PartitionStrategy::Range => key.default_only_direct_child,
        _ => Some(false),
    }
}
