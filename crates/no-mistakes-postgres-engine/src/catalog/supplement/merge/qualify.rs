use super::super::coverage::output_key;
use crate::catalog::{
    from_state::{format_relation_key, format_scoped_reference},
    locations::CatalogLocations,
    names,
    snapshot::Snapshot,
};
use std::collections::BTreeMap;

pub(super) fn normalize_enum_type_spellings(source: &mut Snapshot, observed: &str) {
    let spellings: BTreeMap<String, String> = source
        .enums
        .keys()
        .map(|key| (key.clone(), canonical_enum_key(key, observed)))
        .collect();
    source.enums = std::mem::take(&mut source.enums)
        .into_iter()
        .map(|(key, entry)| (canonical_enum_key(&key, observed), entry))
        .collect();
    for table in source.tables.values_mut() {
        if let Some(columns) = &mut table.columns {
            for column in columns.values_mut() {
                normalize_enum_data_type(&mut column.data_type, &spellings);
            }
        }
    }
    for view in source.views.values_mut() {
        if let Some(columns) = &mut view.columns {
            for column in columns.values_mut() {
                normalize_enum_data_type(&mut column.data_type, &spellings);
            }
        }
    }
}

fn canonical_enum_key(key: &str, observed: &str) -> String {
    let (qualifier, bare) = names::split_name(key);
    match qualifier {
        Some(owner) => format_scoped_reference(&owner, &bare, None),
        None => format_scoped_reference(observed, &bare, Some(observed)),
    }
}

fn normalize_enum_data_type(data_type: &mut String, spellings: &BTreeMap<String, String>) {
    let (base, dims) = array_base(data_type);
    if let Some(canonical) = spellings.get(base) {
        let mut normalized = canonical.clone();
        for _ in 0..dims {
            normalized.push_str("[]");
        }
        *data_type = normalized;
    }
}

fn array_base(data_type: &str) -> (&str, usize) {
    let mut base = data_type;
    let mut dims = 0usize;
    while let Some(stripped) = base.strip_suffix("[]") {
        base = stripped;
        dims += 1;
    }
    (base, dims)
}

pub(super) fn qualify_unscoped_observed_keys(
    source: &mut Snapshot,
    locations: &mut CatalogLocations,
    observed: &str,
) {
    let local_enums: BTreeMap<String, String> = source
        .enums
        .keys()
        .filter_map(|key| {
            let (qualifier, bare) = names::split_key(key);
            qualifier.is_none().then_some((key.clone(), bare))
        })
        .collect();
    for table in source.tables.values_mut() {
        if let Some(parent) = &mut table.partition_of {
            *parent = output_key(parent, Some(observed), None);
        }
        for parent in &mut table.inherited_from {
            *parent = output_key(parent, Some(observed), None);
        }
        for foreign_key in table.foreign_keys.values_mut() {
            foreign_key.referenced_table =
                output_key(&foreign_key.referenced_table, Some(observed), None);
        }
        if let Some(columns) = &mut table.columns {
            for column in columns.values_mut() {
                qualify_enum_column_type(&mut column.data_type, observed, &local_enums);
            }
        }
    }
    for view in source.views.values_mut() {
        if let Some(columns) = &mut view.columns {
            for column in columns.values_mut() {
                qualify_enum_column_type(&mut column.data_type, observed, &local_enums);
            }
        }
    }
    locations.tables = std::mem::take(&mut locations.tables)
        .into_iter()
        .map(|(table, line)| (output_key(&table, Some(observed), None), line))
        .collect();
    locations.columns = std::mem::take(&mut locations.columns)
        .into_iter()
        .map(|((table, column), line)| ((output_key(&table, Some(observed), None), column), line))
        .collect();
    locations.views = std::mem::take(&mut locations.views)
        .into_iter()
        .map(|(view, line)| (output_key(&view, Some(observed), None), line))
        .collect();
}

fn qualify_enum_column_type(
    data_type: &mut String,
    observed: &str,
    local_enums: &BTreeMap<String, String>,
) {
    let (base, dims) = array_base(data_type);
    let (qualifier, decoded) = names::split_name(base);
    let bare = if qualifier.is_none() {
        local_enums.get(base).or_else(|| local_enums.get(&decoded))
    } else {
        None
    };
    if let Some(bare) = bare {
        let mut qualified = format_relation_key(observed, bare, None);
        for _ in 0..dims {
            qualified.push_str("[]");
        }
        *data_type = qualified;
    }
}
