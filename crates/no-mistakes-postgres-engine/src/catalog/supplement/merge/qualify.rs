use super::super::coverage::output_key;
use crate::catalog::{
    from_state::format_relation_key, locations::CatalogLocations, names, snapshot::Snapshot,
};
use no_mistakes_postgres_sql::idents::pg_quote_ident;
use std::collections::BTreeSet;

pub(super) fn qualify_unscoped_observed_keys(
    source: &mut Snapshot,
    locations: &mut CatalogLocations,
    observed: &str,
) {
    let local_enums: BTreeSet<String> = source
        .enums
        .keys()
        .filter_map(|key| {
            let (qualifier, bare) = names::split_key(key);
            qualifier.is_none().then_some(bare)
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
    // The snapshot uses format_type for both keys. Keep its quoting so built-in
    // bigint and the user-defined enum "bigint" stay distinct.
    let local_view_enums: BTreeSet<_> = source
        .enums
        .keys()
        .filter_map(|key| {
            let (qualifier, bare) = names::split_key(key);
            (qualifier.is_none()
                && !no_mistakes_postgres_sql::schema_state::is_catalog_builtin_type_name(&bare))
            .then_some(key.as_str())
        })
        .collect();
    let schema_ident = pg_quote_ident(observed);
    for columns in source
        .views
        .values_mut()
        .filter_map(|view| view.columns.as_mut())
    {
        for column in columns.values_mut() {
            if local_view_enums.contains(column.data_type.trim_end_matches("[]")) {
                column.data_type = format!("{schema_ident}.{}", column.data_type);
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
    local_enums: &BTreeSet<String>,
) {
    let mut base = data_type.as_str();
    let mut dims = 0usize;
    while let Some(stripped) = base.strip_suffix("[]") {
        base = stripped;
        dims += 1;
    }
    let (qualifier, bare) = names::split_name(base);
    if qualifier.is_none() && local_enums.contains(&bare) {
        let mut qualified = format_relation_key(observed, &bare, None);
        for _ in 0..dims {
            qualified.push_str("[]");
        }
        *data_type = qualified;
    }
}
