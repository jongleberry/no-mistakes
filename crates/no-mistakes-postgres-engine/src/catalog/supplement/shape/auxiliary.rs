use super::CatalogSupplement;
use crate::catalog::from_state::format_relation_key;
use crate::catalog::projection_cache::RecoveredQuery;
use crate::catalog::snapshot::{Snapshot, SnapshotView};
use crate::catalog::CatalogObjectRef;
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaState,
};
use std::collections::BTreeMap;

use super::reads::recovered_definition;

pub(super) fn uses_system_relation(relation: &SchemaRelation) -> bool {
    relation.view.as_ref().is_some_and(|view| {
        view.dependencies
            .iter()
            .any(|(schema, _)| schema == "pg_catalog")
            || view.unresolved_relations().iter().any(|source| {
                source.schema.as_deref() == Some("pg_catalog")
                    || (source.schema.is_none() && source.name.starts_with("pg_"))
            })
    })
}

pub(super) fn restore_view(
    views: &mut BTreeMap<String, SnapshotView>,
    recovered_queries: &mut BTreeMap<String, RecoveredQuery>,
    relation: &SchemaRelation,
    key: String,
    supplement: Option<&CatalogSupplement>,
) -> Option<CatalogObjectRef> {
    let view = relation.view.as_ref()?;
    let materialized = relation.kind == SchemaRelationKind::MaterializedView;
    if !view.has_proven_presence() {
        let observed = supplement.and_then(|input| {
            observed_view(&input.database_conflicts, &key, materialized)
                .map(|entry| (&input.database_conflicts, entry))
        });
        if let Some((snapshot, observed)) = observed {
            let mut restored = observed.clone();
            restored.comment.clone_from(&relation.comment);
            restored.definition.clear();
            if let Some((definition, query)) =
                recovered_definition(view, relation, &observed.definition, snapshot)
            {
                restored.definition = definition;
                recovered_queries.insert(key.clone(), query);
            }
            views.insert(key, restored);
            return None;
        }
        views.remove(&key);
        return (!supplement.is_some_and(|input| input.skipped_objects.contains_relation(&key)))
            .then_some({
                if materialized {
                    CatalogObjectRef::MaterializedView(key)
                } else {
                    CatalogObjectRef::View(key)
                }
            });
    }
    if let Some((entry, input)) = views.get_mut(&key).zip(supplement) {
        if entry.definition.is_empty() {
            if let Some((definition, query)) = observed_view(&input.sql, &key, materialized)
                .and_then(|observed| {
                    recovered_definition(view, relation, &observed.definition, &input.sql)
                })
            {
                entry.definition = definition;
                recovered_queries.insert(key, query);
            }
        }
    }
    None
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

fn observed_view<'a>(
    snapshot: &'a Snapshot,
    key: &str,
    materialized: bool,
) -> Option<&'a SnapshotView> {
    snapshot
        .views
        .get(key)
        .filter(|entry| entry.materialized == materialized)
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
