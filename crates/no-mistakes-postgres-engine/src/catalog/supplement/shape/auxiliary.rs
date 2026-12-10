use super::CatalogSupplement;
use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotView};
use crate::catalog::CatalogObjectRef;
use no_mistakes_postgres_sql::schema_state::view_query_relations;
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaState, SchemaView,
};
use std::collections::{BTreeMap, BTreeSet};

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
        let observed = supplement
            .and_then(|input| input.database_conflicts.views.get(&key))
            .filter(|entry| entry.materialized == materialized);
        if let Some(observed) = observed {
            let mut restored = observed.clone();
            restored.comment.clone_from(&relation.comment);
            if !matching_dependencies(view, relation, &restored.definition) {
                restored.definition.clear();
            }
            views.insert(key, restored);
        } else if supplement.is_some_and(|input| input.skipped_objects.contains_relation(&key)) {
            views.remove(&key);
        } else {
            views.insert(
                key,
                SnapshotView {
                    materialized,
                    ..SnapshotView::default()
                },
            );
        }
        return;
    }
    let observed = supplement
        .and_then(|input| input.sql.views.get(&key))
        .filter(|entry| entry.materialized == materialized);
    if let Some((entry, observed)) = views.get_mut(&key).zip(observed) {
        if entry.definition.is_empty()
            && matching_dependencies(view, relation, &observed.definition)
        {
            entry.definition.clone_from(&observed.definition);
        }
    }
}

pub(super) fn restore_moved_views(
    shape: &mut Snapshot,
    state: &SchemaState,
    supplement: Option<&CatalogSupplement>,
) -> BTreeMap<(String, String), (CatalogObjectRef, SchemaProvenance)> {
    let Some(supplement) = supplement else {
        return BTreeMap::new();
    };
    state
        .opaque_statements
        .iter()
        .filter(|statement| statement.query_catalog_only)
        .filter_map(|statement| {
            let key = statement.target.as_ref()?;
            if shape
                .schema
                .as_deref()
                .is_some_and(|schema| schema != key.0)
                || state.relations.contains_key(key)
            {
                return None;
            }
            let kind = state.omitted_relation_kind(key)?;
            let name = format_relation_key(&key.0, &key.1, shape.schema.as_deref());
            let view = supplement.sql.views.get(&name)?;
            let object = match (kind, view.materialized) {
                (SchemaRelationKind::MaterializedView, true) => {
                    CatalogObjectRef::MaterializedView(name.clone())
                }
                (SchemaRelationKind::View, false) => CatalogObjectRef::View(name.clone()),
                _ => return None,
            };
            shape.views.insert(name, view.clone());
            Some((
                key.clone(),
                (
                    object,
                    SchemaProvenance::new(&statement.file, statement.line),
                ),
            ))
        })
        .collect()
}

fn matching_dependencies(view: &SchemaView, relation: &SchemaRelation, definition: &str) -> bool {
    view_query_relations(definition).is_some_and(|observed| {
        let observed = observed
            .into_iter()
            .map(|source| {
                (
                    source.schema.unwrap_or_else(|| relation.schema.clone()),
                    source.name,
                )
            })
            .collect::<BTreeSet<_>>();
        if view.dependencies_complete {
            observed == view.dependencies
        } else {
            view.dependencies.is_subset(&observed)
        }
    })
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
        }
    }
    locations
}
