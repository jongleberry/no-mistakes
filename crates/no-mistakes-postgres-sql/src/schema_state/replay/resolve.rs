mod inheritance_order;
use crate::schema_state::events::SqlQualifiedName;
use crate::schema_state::model::{OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::objects::{SchemaColumn, SchemaRelation};
use crate::schema_state::SchemaState;
use crate::types::SqlUnanalyzableStatement;
pub(in crate::schema_state::replay) use inheritance_order::{
    descendant_closure, drop_descendant_closure, inheritance_order,
};

mod unsupported_ddl;
use unsupported_ddl::unanalyzable_categories;

pub(super) fn apply_unanalyzable(
    state: &mut SchemaState,
    file: &str,
    stmt: &SqlUnanalyzableStatement,
) {
    let routine_drop = stmt.drops_routine_inventory();
    let categories = match unanalyzable_categories(stmt) {
        Some(categories) => categories,
        None if routine_drop => Vec::new(),
        None => return,
    };
    if categories.contains(&SchemaCoverageCategory::Columns) && !stmt.preserves_table_presence {
        state.has_unmodeled_temp_tables = true;
        state.dropped_tables.clear();
    }
    let provenance = SchemaProvenance::new(file, stmt.line);
    let reason = format!("unanalyzable SQL statement `{}`", stmt.head);
    poison_all_defined(state, &categories, &reason, &provenance);
    if routine_drop {
        state.record_routine_inventory_drop(stmt.restricted_routine_schemas.clone());
    }
}

pub(super) fn apply_opaque(
    state: &mut SchemaState,
    target: Option<&SqlQualifiedName>,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let Some(key) = target.and_then(|target| relation_key(state, target)) else {
        poison_all_defined(state, categories, reason, provenance);
        return;
    };
    if categories.contains(&SchemaCoverageCategory::Triggers) {
        super::dependencies::invalidate_partition_triggers(state, &key, reason, provenance);
    }
    let relation = state.relations.get_mut(&key).expect("resolved DDL target");
    for category in categories {
        relation.mark_unknown(*category, reason, provenance);
    }
    state.opaque_statements.push(OpaqueSchemaStatement {
        file: provenance.file.clone(),
        line: provenance.line,
        reason: reason.to_string(),
        target: Some(key),
        categories: categories.to_vec(),
    });
}

pub(super) fn apply_scoped_opaque(
    state: &mut SchemaState,
    target: &SqlQualifiedName,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    if relation_key(state, target).is_some() {
        apply_opaque(state, Some(target), categories, reason, provenance);
    } else {
        let schema = creation_schema(state, target.schema.as_deref());
        state.opaque_statements.push(OpaqueSchemaStatement {
            file: provenance.file.clone(),
            line: provenance.line,
            reason: reason.to_string(),
            target: Some((schema, target.name.clone())),
            categories: categories.to_vec(),
        });
    }
}

pub(super) fn apply_additive_index_opaque(
    state: &mut SchemaState,
    key: (String, String),
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("resolved DDL target");
    relation
        .coverage
        .mark_unknown(SchemaCoverageCategory::Indexes, reason, provenance);
    state.opaque_statements.push(OpaqueSchemaStatement {
        file: provenance.file.clone(),
        line: provenance.line,
        reason: reason.to_string(),
        target: Some(key),
        categories: vec![SchemaCoverageCategory::Indexes],
    });
}

pub(super) fn poison_all_defined(
    state: &mut SchemaState,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    if !categories.is_empty() {
        for rel in state.relations.values_mut() {
            for category in categories {
                rel.mark_unknown(*category, reason, provenance);
            }
        }
    }
    state.opaque_statements.push(OpaqueSchemaStatement {
        file: provenance.file.clone(),
        line: provenance.line,
        reason: reason.to_string(),
        target: None,
        categories: categories.to_vec(),
    });
}

pub(super) fn creation_schema(state: &SchemaState, explicit: Option<&str>) -> String {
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

pub(super) fn effective_search_path(state: &SchemaState) -> Vec<String> {
    if state.search_path.iter().any(|schema| schema == "pg_temp") {
        state.search_path.clone()
    } else {
        std::iter::once("pg_temp".to_string())
            .chain(state.search_path.iter().cloned())
            .collect()
    }
}

pub(super) fn relation_key(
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

pub(in crate::schema_state::replay) fn regclass_relation_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    if name.schema.is_some() {
        return relation_key(state, name);
    }
    let schema = effective_search_path(state).into_iter().find(|schema| {
        schema_name_taken(state, schema, &name.name)
            || state
                .possible_tables
                .contains_key(&(schema.clone(), name.name.clone()))
    })?;
    let key = (schema, name.name.clone());
    state.relations.contains_key(&key).then_some(key)
}

pub(super) fn existing_mut<'a>(
    state: &'a mut SchemaState,
    name: &SqlQualifiedName,
) -> Option<&'a mut SchemaRelation> {
    let key = relation_key(state, name)?;
    state.relations.get_mut(&key)
}

pub(super) fn column_mut<'a>(
    state: &'a mut SchemaState,
    table: &SqlQualifiedName,
    column: &str,
) -> Option<&'a mut SchemaColumn> {
    existing_mut(state, table)?
        .columns
        .iter_mut()
        .find(|col| col.name == column)
}

pub(super) fn schema_name_taken(state: &SchemaState, schema: &str, name: &str) -> bool {
    let key = (schema.to_string(), name.to_string());
    state.relations.contains_key(&key)
        || state.sequences.contains_key(&key)
        || state
            .relations
            .iter()
            .any(|((s, _), rel)| s == schema && rel.indexes.contains_key(name))
}
