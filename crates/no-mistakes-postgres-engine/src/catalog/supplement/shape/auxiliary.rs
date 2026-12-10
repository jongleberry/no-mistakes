use super::CatalogSupplement;
use crate::catalog::from_state::format_relation_key;
use crate::catalog::names::split_name;
use crate::catalog::snapshot::{Snapshot, SnapshotView};
use crate::catalog::CatalogObjectRef;
use no_mistakes_postgres_sql::schema_state::view_query_evidence;
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaState, SchemaView,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn restore_view(
    views: &mut BTreeMap<String, SnapshotView>,
    relation: &SchemaRelation,
    key: String,
    supplement: Option<&CatalogSupplement>,
) -> Option<CatalogObjectRef> {
    let view = relation.view.as_ref()?;
    let materialized = relation.kind == SchemaRelationKind::MaterializedView;
    if !view.has_proven_presence() {
        let observed = supplement
            .and_then(|input| input.database_conflicts.views.get(&key))
            .filter(|entry| entry.materialized == materialized);
        if let Some(observed) = observed {
            let mut restored = observed.clone();
            restored.comment.clone_from(&relation.comment);
            if !matching_reads(view, relation, &restored.definition) {
                restored.definition.clear();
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
    let observed = supplement
        .and_then(|input| input.sql.views.get(&key))
        .filter(|entry| entry.materialized == materialized);
    if let Some((entry, observed)) = views.get_mut(&key).zip(observed) {
        if entry.definition.is_empty() && matching_reads(view, relation, &observed.definition) {
            entry.definition.clone_from(&observed.definition);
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

fn matching_reads(view: &SchemaView, relation: &SchemaRelation, definition: &str) -> bool {
    let (Some(authored), Some(observed)) = (
        view_query_evidence(&view.definition),
        view_query_evidence(definition),
    ) else {
        return false;
    };
    let observed_relations = observed
        .relations
        .into_iter()
        .map(|source| {
            (
                source.schema.unwrap_or_else(|| relation.schema.clone()),
                source.name,
            )
        })
        .collect::<BTreeSet<_>>();
    let authored_columns = view
        .direct_column_reads()
        .unwrap_or(&authored.usage.columns);
    let Some(bindings) = matching_relations(view, &observed_relations) else {
        return false;
    };
    authored_columns == &observed.usage.columns
        && wildcard_reads(&authored.usage, &relation.schema, &bindings)
            == wildcard_reads(&observed.usage, &relation.schema, &BTreeMap::new())
}

fn matching_relations<'a>(
    view: &SchemaView,
    observed: &'a BTreeSet<(String, String)>,
) -> Option<BTreeMap<&'a str, &'a str>> {
    let mut matched: BTreeSet<_> = view.dependencies.iter().collect();
    let mut bindings = BTreeMap::new();
    for source in view.unresolved_relations() {
        let relation = if let Some(schema) = &source.schema {
            observed.get(&(schema.clone(), source.name.clone()))?
        } else {
            let visible = view.unresolved_source_schemas()?;
            let mut candidates = observed
                .iter()
                .filter(|(schema, name)| name == &source.name && visible.contains(schema));
            let relation = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            bindings.insert(relation.1.as_str(), relation.0.as_str());
            relation
        };
        // Qualified and unqualified references can identify the same relation.
        matched.insert(relation);
    }
    matched.into_iter().eq(observed.iter()).then_some(bindings)
}

fn wildcard_reads(
    usage: &SqlCatalogUsage,
    schema: &str,
    bindings: &BTreeMap<&str, &str>,
) -> BTreeSet<(String, String)> {
    usage
        .wildcard_relations
        .iter()
        .map(|source| {
            let (owner, name) = split_name(source);
            let owner = owner.unwrap_or_else(|| {
                bindings
                    .get(name.as_str())
                    .copied()
                    .unwrap_or(schema)
                    .to_owned()
            });
            (owner, name)
        })
        .collect()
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
