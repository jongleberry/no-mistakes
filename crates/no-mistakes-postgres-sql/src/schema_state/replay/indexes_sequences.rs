pub(super) mod ownership;
use super::resolve;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaCreateIndex};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::objects::{SchemaIndex, SchemaIndexKey, SchemaSequence};
use crate::schema_state::SchemaState;
use ownership::resolve_owner;
use std::collections::BTreeSet;

pub(super) fn create_index(
    state: &mut SchemaState,
    index: &SqlSchemaCreateIndex,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, &index.table) else {
        return;
    };
    if index.name.is_none()
        && index
            .keys
            .iter()
            .any(|key| key.column.is_none() && key.inferred_name.is_none())
    {
        resolve::apply_opaque(
            state,
            Some(&index.table),
            &[SchemaCoverageCategory::Indexes],
            "unnamed expression index name cannot be inferred statically",
            provenance,
        );
        return;
    }
    let name = index
        .name
        .as_ref()
        .map(|n| n.name.clone())
        .unwrap_or_else(|| {
            let columns = default_index_columns(index);
            super::names::allocate_schema_name(state, &key.0, &key.1, Some(&columns), "idx")
        });
    if index.if_not_exists && resolve::schema_name_taken(state, &key.0, &name) {
        return;
    }
    let Some(rel) = state.relations.get_mut(&key) else {
        return;
    };
    let keys = index
        .keys
        .iter()
        .map(|key| SchemaIndexKey {
            column: key.column.clone(),
            expression: key.expression.clone(),
            opclass: key.opclass.clone(),
            descending: key.descending,
            nulls_first: key.nulls_first,
            ordering_supported: key.column.is_some()
                && key.opclass.is_none()
                && index.access_method.eq_ignore_ascii_case("btree"),
        })
        .collect();
    rel.indexes.insert(
        name.clone(),
        SchemaIndex {
            name,
            access_method: index.access_method.clone(),
            unique: index.unique,
            primary: false,
            constraint_backed: false,
            immediate: true,
            keys,
            include_columns: index.include_columns.clone(),
            predicate: index.predicate.clone(),
            definition: index.definition.clone(),
            provenance: provenance.clone(),
        },
    );
}

pub(super) fn drop_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let schemas = match &name.schema {
        Some(schema) => vec![schema.clone()],
        None => resolve::effective_search_path(state),
    };
    let mut dropped_owner = None;
    for schema in &schemas {
        for ((rel_schema, rel_name), rel) in &mut state.relations {
            if rel_schema == schema && rel.indexes.remove(&name.name).is_some() {
                dropped_owner = Some((rel_schema.clone(), rel_name.clone()));
                break;
            }
        }
        if dropped_owner.is_some() {
            break;
        }
    }
    if cascade
        && (dropped_owner.is_some()
            || !if_exists
            || !state.opaque_statements.is_empty()
            || state.relations.iter().any(|((schema, _), relation)| {
                schemas.contains(schema) && !relation.coverage.indexes.is_proven()
            }))
    {
        super::dependencies::invalidate_referencing_constraints(
            state,
            dropped_owner,
            "DROP INDEX CASCADE may drop dependent foreign keys",
            provenance,
        );
    }
}

pub(super) fn create_sequence(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_not_exists: bool,
    temporary: bool,
    owned_by: Option<Option<&[String]>>,
    provenance: &SchemaProvenance,
) {
    let schema = if temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, name.schema.as_deref())
    };
    let key = (schema.clone(), name.name.clone());
    let resolved_change = owned_by
        .flatten()
        .and_then(|parts| resolve_owner(state, parts));
    if if_not_exists && resolve::schema_name_taken(state, &schema, &name.name) {
        return;
    }
    state.sequences.insert(
        key,
        SchemaSequence {
            schema,
            name: name.name.clone(),
            owned_by: resolved_change,
            provenance: provenance.clone(),
        },
    );
}

pub(super) fn opaque_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let schemas = match &name.schema {
        Some(schema) => vec![schema.clone()],
        None => resolve::effective_search_path(state),
    };
    let owner = schemas.iter().find_map(|schema| {
        state
            .relations
            .iter()
            .find(|((s, _), rel)| s == schema && rel.indexes.contains_key(&name.name))
            .map(|((s, t), _)| SqlQualifiedName {
                schema: Some(s.clone()),
                name: t.clone(),
            })
    });
    resolve::apply_opaque(
        state,
        owner.as_ref(),
        &[SchemaCoverageCategory::Indexes],
        reason,
        provenance,
    );
}

fn default_index_columns(index: &SqlSchemaCreateIndex) -> String {
    let mut occupied = BTreeSet::new();
    let parts: Vec<_> = index
        .keys
        .iter()
        .filter_map(|key| key.column.as_deref().or(key.inferred_name.as_deref()))
        .chain(index.include_columns.iter().map(String::as_str))
        .map(|base| {
            let name = resolve::allocate_name(base, |candidate| occupied.contains(candidate));
            occupied.insert(name.clone());
            name
        })
        .collect();
    parts.join("_")
}
