use crate::schema_state::events::SqlQualifiedName;
use crate::schema_state::objects::{SchemaColumn, SchemaRelation};
use crate::schema_state::SchemaState;

pub(in crate::schema_state::replay) fn creation_schema(
    state: &SchemaState,
    explicit: Option<&str>,
) -> String {
    if let Some(schema) = explicit {
        return schema.to_string();
    }
    state
        .search_path
        .iter()
        .find(|schema| !matches!(schema.as_str(), "pg_catalog" | "$user" | "pg_temp"))
        .cloned()
        .unwrap_or_else(|| "public".to_string())
}

pub(in crate::schema_state::replay) fn effective_search_path(state: &SchemaState) -> Vec<String> {
    if state.search_path.iter().any(|schema| schema == "pg_temp") {
        state.search_path.clone()
    } else {
        std::iter::once("pg_temp".to_string())
            .chain(state.search_path.iter().cloned())
            .collect()
    }
}

pub(in crate::schema_state::replay) fn relation_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        return state.relations.contains_key(&key).then_some(key);
    }
    effective_search_path(state)
        .into_iter()
        .map(|schema| (schema, name.name.clone()))
        .find(|key| state.relations.contains_key(key) || state.possible_tables.contains_key(key))
        .filter(|key| state.relations.contains_key(key))
}

pub(in crate::schema_state::replay) fn existing_mut<'a>(
    state: &'a mut SchemaState,
    name: &SqlQualifiedName,
) -> Option<&'a mut SchemaRelation> {
    let key = relation_key(state, name)?;
    state.relations.get_mut(&key)
}

pub(in crate::schema_state::replay) fn column_mut<'a>(
    state: &'a mut SchemaState,
    table: &SqlQualifiedName,
    column: &str,
) -> Option<&'a mut SchemaColumn> {
    existing_mut(state, table)?
        .columns
        .iter_mut()
        .find(|col| col.name == column)
}

pub(in crate::schema_state::replay) fn schema_name_taken(
    state: &SchemaState,
    schema: &str,
    name: &str,
) -> bool {
    let key = (schema.to_string(), name.to_string());
    state.relations.contains_key(&key)
        || state.sequences.contains_key(&key)
        || schema_relations(state, schema).any(|relation| relation.indexes.contains_key(name))
}

pub(in crate::schema_state::replay) fn schema_relations<'a>(
    state: &'a SchemaState,
    schema: &'a str,
) -> impl Iterator<Item = &'a SchemaRelation> {
    state
        .relations
        .range((schema.to_owned(), String::new())..)
        .take_while(move |((owner, _), _)| owner == schema)
        .map(|(_, relation)| relation)
}

#[cfg(test)]
mod tests;
