use super::scan::{eligible_tables, primary_index_name};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::SchemaProvenance;

pub fn first_unknown_key_type(
    catalog: &SchemaCatalog,
    check_primary_keys: bool,
    check_foreign_keys: bool,
) -> Option<&SchemaProvenance> {
    eligible_tables(catalog)
        .flat_map(|table| {
            let primary = table
                .primary_key
                .iter()
                .filter(|_| check_primary_keys && primary_index_name(table).is_some())
                .flatten();
            let foreign = table
                .foreign_keys
                .iter()
                .filter(|_| check_foreign_keys)
                .flat_map(|key| &key.columns);
            primary
                .chain(foreign)
                .filter_map(|name| catalog.unknown_shape_column_type(&table.name, name))
        })
        .min()
}

pub(super) fn unresolved_allowances(
    catalog: &SchemaCatalog,
    compiled: &super::Compiled,
    allow: &no_mistakes_postgres_engine::AllowList,
) -> Vec<usize> {
    use no_mistakes_postgres_engine::{canonical_key, CatalogObjectRef};
    use std::collections::BTreeSet;

    if allow.entry_keys().next().is_none() || catalog.first_unknown_shape_column_type().is_none() {
        return Vec::new();
    }
    let mut deferred = BTreeSet::new();
    for table in eligible_tables(catalog) {
        let primary = table
            .primary_key
            .iter()
            .filter(|_| compiled.check_primary_keys)
            .zip(primary_index_name(table));
        let foreign = table
            .foreign_keys
            .iter()
            .filter(|_| compiled.check_foreign_keys)
            .map(|key| (&key.columns, key.name.as_str()));
        for (columns, name) in primary.chain(foreign) {
            if columns
                .iter()
                .any(|column| !catalog.shape_column_type_known(&table.name, column))
            {
                let key = CatalogObjectRef::Constraint {
                    table: table.name.clone(),
                    name: name.to_owned(),
                };
                deferred.insert(canonical_key(&key.to_string()));
            }
        }
    }
    allow
        .entry_keys()
        .filter_map(|(index, key)| deferred.contains(key).then_some(index))
        .collect()
}
