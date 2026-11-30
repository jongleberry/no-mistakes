use crate::codebase::postgres::{SqlCreateIndexMetadata, SqlIndexParam};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct LiveIndex<'a> {
    pub(super) rel: String,
    pub(super) path: &'a Path,
    pub(super) index: &'a SqlCreateIndexMetadata,
}

pub(super) fn is_redundant_prefix(shorter: &LiveIndex<'_>, longer: &LiveIndex<'_>) -> bool {
    if shorter.rel == longer.rel
        && shorter.index.line == longer.index.line
        && shorter.index.name == longer.index.name
    {
        return false;
    }
    covers(shorter.index, longer.index, false)
}

/// The one redundancy comparison shared by SQL-file and catalog mode. `same_key_covered`
/// lets a single-key index be covered by an equal-width single-key constraint-backed index.
pub(super) fn covers(
    shorter: &SqlCreateIndexMetadata,
    longer: &SqlCreateIndexMetadata,
    same_key_covered: bool,
) -> bool {
    !shorter.unique
        && shorter.table_name == longer.table_name
        && shorter.access_method == "btree"
        && longer.access_method == "btree"
        && shorter.predicate_key == longer.predicate_key
        && included_columns_subsumed(shorter, longer)
        && is_strict_column_prefix(shorter, longer, same_key_covered)
}

fn is_strict_column_prefix(
    shorter: &SqlCreateIndexMetadata,
    longer: &SqlCreateIndexMetadata,
    same_key_covered: bool,
) -> bool {
    !shorter.columns.is_empty()
        && (shorter.columns.len() < longer.columns.len()
            || (same_key_covered && shorter.columns.len() == 1 && longer.columns.len() == 1))
        && shorter
            .columns
            .iter()
            .zip(longer.columns.iter())
            .all(|(left, right)| compatible_index_param(left, right, shorter.columns.len() == 1))
}

fn compatible_index_param(left: &SqlIndexParam, right: &SqlIndexParam, single_key: bool) -> bool {
    let same_direction = btree_ordering(left) == btree_ordering(right);
    let same_null_placement = btree_nulls(left) == btree_nulls(right);
    matches!((&left.name, &right.name), (Some(a), Some(b)) if a == b)
        && left.opclass == right.opclass
        && ((same_direction && same_null_placement)
            || (single_key && !same_direction && !same_null_placement))
}

fn btree_ordering(param: &SqlIndexParam) -> &str {
    param.ordering.as_deref().unwrap_or("asc")
}

fn btree_nulls(param: &SqlIndexParam) -> &str {
    match param.nulls_ordering.as_deref() {
        Some(nulls) => nulls,
        None if btree_ordering(param) == "desc" => "first",
        None => "last",
    }
}

fn included_columns_subsumed(
    shorter: &SqlCreateIndexMetadata,
    longer: &SqlCreateIndexMetadata,
) -> bool {
    if shorter.include_columns.is_empty() {
        return true;
    }
    let longer_columns: BTreeSet<&str> = longer
        .columns
        .iter()
        .filter_map(|column| column.name.as_deref())
        .chain(longer.include_columns.iter().map(String::as_str))
        .collect();
    shorter
        .include_columns
        .iter()
        .all(|column| longer_columns.contains(column.as_str()))
}

pub(super) fn describe_index(index: &SqlCreateIndexMetadata) -> String {
    index
        .raw_name
        .clone()
        .or_else(|| index.name.clone())
        .unwrap_or_else(|| {
            let columns = index
                .columns
                .iter()
                .map(|column| column.name.as_deref().unwrap_or("<expr>"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("implicit index on ({columns})")
        })
}
