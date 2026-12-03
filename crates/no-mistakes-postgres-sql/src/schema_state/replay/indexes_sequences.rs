use super::resolve;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaCreateIndex, SqlSchemaIndexKeyDef};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::objects::{SchemaIndex, SchemaIndexKey, SchemaSequence};
use crate::schema_state::SchemaState;

pub(super) fn create_index(
    state: &mut SchemaState,
    index: &SqlSchemaCreateIndex,
    provenance: &SchemaProvenance,
) {
    let key = resolve::relation_key(state, &index.table);
    if !state.relations.contains_key(&key) {
        return;
    }
    let name = index
        .name
        .as_ref()
        .map(|n| n.name.clone())
        .unwrap_or_else(|| {
            let base = default_index_name(&key.1, &index.keys);
            resolve::allocate_schema_name(state, &key.0, &base)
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

pub(super) fn drop_index(state: &mut SchemaState, name: &SqlQualifiedName) {
    if let Some(schema) = &name.schema {
        for ((rel_schema, _), rel) in &mut state.relations {
            if rel_schema == schema {
                rel.indexes.remove(&name.name);
            }
        }
        return;
    }
    for schema in std::iter::once("pg_temp")
        .chain(state.search_path.iter().map(String::as_str))
        .collect::<Vec<_>>()
    {
        let mut removed = false;
        for ((rel_schema, _), rel) in &mut state.relations {
            if rel_schema == schema && rel.indexes.remove(&name.name).is_some() {
                removed = true;
            }
        }
        if removed {
            return;
        }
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
    let resolved_change = owned_by.map(|target| {
        target.and_then(|parts| match parts {
            [table, column] => {
                let (s, t) = resolve::relation_key(
                    state,
                    &SqlQualifiedName {
                        schema: None,
                        name: table.clone(),
                    },
                );
                Some((s, t, column.clone()))
            }
            [.., owner_schema, table, column] => {
                Some((owner_schema.clone(), table.clone(), column.clone()))
            }
            _ => None,
        })
    });
    if let Some(existing) = state.sequences.get_mut(&key) {
        if let Some(owner) = resolved_change {
            existing.owned_by = owner;
        } else if !if_not_exists {
            existing.provenance = provenance.clone();
        }
        return;
    }
    if if_not_exists && resolve::schema_name_taken(state, &schema, &name.name) {
        return;
    }
    state.sequences.insert(
        key,
        SchemaSequence {
            schema,
            name: name.name.clone(),
            owned_by: resolved_change.flatten(),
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
    let schemas: Vec<String> = match &name.schema {
        Some(schema) => vec![schema.clone()],
        None => std::iter::once("pg_temp".to_string())
            .chain(state.search_path.iter().cloned())
            .collect(),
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

fn default_index_name(table: &str, keys: &[SqlSchemaIndexKeyDef]) -> String {
    let parts: Vec<&str> = keys
        .iter()
        .filter_map(|key| key.column.as_deref())
        .collect();
    if parts.is_empty() {
        format!("{table}_expr_idx")
    } else {
        format!("{table}_{}_idx", parts.join("_"))
    }
}
