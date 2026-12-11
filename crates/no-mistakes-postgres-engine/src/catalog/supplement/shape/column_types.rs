use super::{
    format_relation_key, CatalogSupplement, SchemaProvenance, SchemaState, UnknownColumnTypes,
};
use crate::catalog::from_state::format_scoped_reference;
use crate::catalog::migration_shape::ColumnTypeGap;
use crate::catalog::names::split_name;
use crate::catalog::snapshot::{Snapshot, SnapshotEnum};
use std::collections::BTreeMap;

pub(super) fn project(
    shape: &mut Snapshot,
    state: &SchemaState,
    supplement: Option<&CatalogSupplement>,
    unknown: &mut UnknownColumnTypes,
    enums: &mut BTreeMap<String, SchemaProvenance>,
) {
    let schema = shape.schema.as_deref();
    let reconciled = supplement.map(|input| &input.sql);
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|scope| scope != owner) || !relation.coverage.columns.is_proven() {
            continue;
        }
        let table_name = format_relation_key(owner, name, schema);
        let Some(projected) = shape
            .tables
            .get_mut(&table_name)
            .and_then(|table| table.columns.as_mut())
        else {
            continue;
        };
        let supplied = reconciled
            .and_then(|snapshot| snapshot.tables.get(&table_name))
            .and_then(|table| table.columns.as_ref());
        for (column, uncertainty) in relation
            .columns
            .iter()
            .filter_map(|column| Some((column, column.type_uncertainty.as_ref()?)))
        {
            if let Some((supplied, target)) = supplied
                .and_then(|columns| columns.get(&column.name))
                .filter(|supplied| supplied.type_uncertainty.is_none())
                .zip(projected.get_mut(&column.name))
            {
                target.type_uncertainty = None;
                target.data_type.clone_from(&supplied.data_type);
                target.comment.clone_from(&supplied.comment);
                let name = supplied.data_type.trim_end_matches("[]");
                if let Some((key, entry)) =
                    reconciled.and_then(|snapshot| enum_entry(snapshot, name))
                {
                    shape
                        .enums
                        .entry(key.clone())
                        .or_insert_with(|| entry.clone());
                    enums
                        .entry(key.clone())
                        .or_insert_with(|| uncertainty.origin.clone());
                }
            } else if uncertainty.possible_schemas.shadowed_enum().is_none() {
                unknown.entry(table_name.clone()).or_default().insert(
                    column.name.clone(),
                    ColumnTypeGap {
                        origin: uncertainty.origin.clone(),
                        comment_known: column.authored_comment_at().is_some()
                            || column.comment.is_some(),
                    },
                );
            }
        }
    }
}

fn enum_entry<'a>(snapshot: &'a Snapshot, name: &str) -> Option<(&'a String, &'a SnapshotEnum)> {
    if let Some(entry) = snapshot.enums.get_key_value(name) {
        return Some(entry);
    }
    let (owner, bare) = split_name(name);
    let owner = owner?;
    let key = format_scoped_reference(&owner, &bare, snapshot.schema.as_deref());
    snapshot.enums.get_key_value(&key)
}
