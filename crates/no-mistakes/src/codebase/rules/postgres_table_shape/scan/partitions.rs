use super::{report, shape_text, CatalogObjectRef, CatalogTable, RuleFinding, Shape};
use crate::codebase::postgres::PartitionStrategy;

pub(super) fn matches(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    shape: &Shape,
    table: &CatalogTable,
    object: &CatalogObjectRef,
) -> bool {
    if !shape.match_default_only_range_partition {
        return true;
    }
    let Some(key) = &table.partition_key else {
        return false;
    };
    if key.strategy != PartitionStrategy::Range {
        return false;
    }
    match key.default_only {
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
