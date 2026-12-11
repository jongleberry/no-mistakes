use super::CatalogSupplement;
use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotView};
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaState,
};
use std::collections::BTreeMap;

pub(super) fn restore_view(
    views: &mut BTreeMap<String, SnapshotView>,
    relation: &SchemaRelation,
    key: String,
    supplement: Option<&CatalogSupplement>,
) {
    let Some(view) = relation.view.as_ref() else {
        return;
    };
    let materialized = relation.kind == SchemaRelationKind::MaterializedView;
    if !view.has_proven_presence() {
        // The SQL projection can retain a placeholder after an unresolved drop.
        // Only the observed projection can confirm that it remains present.
        let observed = supplement
            .and_then(|input| input.database_conflicts.views.get(&key))
            .filter(|entry| entry.materialized == materialized);
        if let Some(observed) = observed {
            let mut restored = observed.clone();
            restored.comment.clone_from(&relation.comment);
            views.insert(key, restored);
        } else {
            views.remove(&key);
        }
        return;
    }
    let observed = supplement
        .and_then(|input| input.sql.views.get(&key))
        .filter(|entry| entry.materialized == materialized);
    views.entry(key).or_insert_with(|| SnapshotView {
        materialized,
        definition: observed
            .map(|entry| entry.definition.clone())
            .unwrap_or_default(),
        indexes: None,
        columns: None,
        comment: relation.comment.clone(),
    });
}

// A resolved column type gives a scoped identity for an enum even when its
// declaration was outside the selected migration files.
pub(super) fn fill_referenced_enums(
    shape: &mut Snapshot,
    state: &SchemaState,
    supplement: Option<&CatalogSupplement>,
) -> BTreeMap<String, SchemaProvenance> {
    let mut locations = BTreeMap::new();
    let Some(observed) = supplement else {
        return locations;
    };
    let schema = shape.schema.as_deref();
    let mut import_enum = |data_type: &str, origin: &SchemaProvenance| {
        let data_type = data_type.trim_end_matches("[]");
        if let Some(entry) = observed.sql.enums.get(data_type) {
            shape
                .enums
                .entry(data_type.to_owned())
                .or_insert_with(|| entry.clone());
            locations
                .entry(data_type.to_owned())
                .or_insert_with(|| origin.clone());
        }
    };
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|scope| scope != owner) {
            continue;
        }
        let table = format_relation_key(owner, name, schema);
        let columns = shape
            .tables
            .get(&table)
            .and_then(|table| table.columns.as_ref());
        if let CategoryCoverage::Unknown { file, line, .. } = &relation.coverage.columns {
            let origin = SchemaProvenance::new(file, *line);
            for column in columns.into_iter().flat_map(BTreeMap::values) {
                import_enum(&column.data_type, &origin);
            }
            continue;
        }
        for authored in &relation.columns {
            if authored.possible_type_schemas.is_empty() {
                continue;
            }
            let Some(column) = columns
                .and_then(|columns| columns.get(&authored.name))
                .filter(|column| !column.uncertain_type_owner())
            else {
                continue;
            };
            import_enum(&column.data_type, &authored.provenance);
        }
    }
    locations
}
