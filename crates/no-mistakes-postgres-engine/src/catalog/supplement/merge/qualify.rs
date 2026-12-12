use super::super::coverage::output_key;
use crate::catalog::{enum_types::EnumTypeKey, locations::CatalogLocations, snapshot::Snapshot};
use std::collections::BTreeMap;

pub(super) fn normalize_enum_type_spellings(
    source: &mut Snapshot,
    observed: &str,
    output_schema: Option<&str>,
) {
    let spellings: BTreeMap<(String, String), String> = source
        .enums
        .keys()
        .map(|key| {
            let identity = EnumTypeKey::parse(key, observed);
            (
                (identity.schema().to_string(), identity.name().to_string()),
                identity.render(output_schema),
            )
        })
        .collect();
    source.enums = std::mem::take(&mut source.enums)
        .into_iter()
        .map(|(key, entry)| {
            (
                EnumTypeKey::parse(&key, observed).render(output_schema),
                entry,
            )
        })
        .collect();
    for table in source.tables.values_mut() {
        if let Some(columns) = &mut table.columns {
            for column in columns.values_mut() {
                normalize_enum_data_type(&mut column.data_type, &spellings, observed);
            }
        }
    }
    for view in source.views.values_mut() {
        if let Some(columns) = &mut view.columns {
            for column in columns.values_mut() {
                normalize_enum_data_type(&mut column.data_type, &spellings, observed);
            }
        }
    }
}

fn normalize_enum_data_type(
    data_type: &mut String,
    spellings: &BTreeMap<(String, String), String>,
    observed: &str,
) {
    let (base, dims) = array_base(data_type);
    let Some(identity) = EnumTypeKey::parse_type_spelling(base, observed) else {
        return;
    };
    let key = (identity.schema().to_string(), identity.name().to_string());
    if let Some(canonical) = spellings.get(&key) {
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
