use crate::schema_state::{
    events::SqlQualifiedName,
    model::{OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance},
    objects::{SchemaColumn, SchemaRelation},
    SchemaState,
};
use crate::types::SqlUnanalyzableStatement;

mod unsupported_ddl;
use unsupported_ddl::unanalyzable_categories;

pub(super) fn apply_unanalyzable(
    state: &mut SchemaState,
    file: &str,
    stmt: &SqlUnanalyzableStatement,
) {
    let Some(categories) = unanalyzable_categories(stmt) else {
        return;
    };
    let provenance = SchemaProvenance::new(file, stmt.line);
    let reason = format!("unanalyzable SQL statement `{}`", stmt.head);
    poison_all_defined(state, &categories, &reason, &provenance);
}

pub(super) fn apply_opaque(
    state: &mut SchemaState,
    target: Option<&SqlQualifiedName>,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    if let Some(key) = target.and_then(|target| relation_key(state, target)) {
        if categories.contains(&SchemaCoverageCategory::Triggers) {
            super::dependencies::invalidate_partition_triggers(state, &key, reason, provenance);
        }
        if let Some(rel) = state.relations.get_mut(&key) {
            for category in categories {
                rel.coverage.mark_unknown(*category, reason, provenance);
            }
            state.opaque_statements.push(OpaqueSchemaStatement {
                file: provenance.file.clone(),
                line: provenance.line,
                reason: reason.to_string(),
                target: Some(key),
                categories: categories.to_vec(),
            });
            return;
        }
    }
    poison_all_defined(state, categories, reason, provenance);
}

pub(super) fn poison_all_defined(
    state: &mut SchemaState,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    for rel in state.relations.values_mut() {
        for category in categories {
            rel.coverage.mark_unknown(*category, reason, provenance);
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
        .find(|key| state.relations.contains_key(key))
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

pub(super) struct Descendants {
    pub(super) dropped: Vec<(String, String)>,
    pub(super) uncertain: Vec<(String, String)>,
}

pub(super) fn descendant_closure(
    state: &SchemaState,
    root: (String, String),
    include_inheritance: bool,
) -> Descendants {
    let mut queue = vec![(root.clone(), true)];
    let mut dropped = vec![root];
    let mut uncertain = Vec::<(String, String)>::new();
    let mut cursor = 0;
    while cursor < queue.len() {
        let (parent, parent_dropped) = queue[cursor].clone();
        cursor += 1;
        let children: Vec<_> = state
            .relations
            .iter()
            .filter(|(rel_key, rel)| {
                !dropped.contains(rel_key)
                    && !uncertain.contains(rel_key)
                    && (rel.partition_of.as_ref() == Some(&parent)
                        || (include_inheritance && rel.inherited_from.contains(&parent)))
            })
            .map(|(rel_key, rel)| {
                (
                    rel_key.clone(),
                    parent_dropped && rel.coverage.partitions.is_proven(),
                )
            })
            .collect();
        for (child, child_dropped) in children {
            queue.push((child.clone(), child_dropped));
            if child_dropped {
                dropped.push(child);
            } else {
                uncertain.push(child);
            }
        }
    }
    Descendants { dropped, uncertain }
}

pub(super) fn schema_name_taken(
    state: &SchemaState,
    views: Option<&std::collections::BTreeSet<(String, String)>>,
    schema: &str,
    name: &str,
) -> bool {
    let key = (schema.to_string(), name.to_string());
    state.relations.contains_key(&key)
        || state.sequences.contains_key(&key)
        || views.is_some_and(|views| views.contains(&key))
        || state
            .relations
            .iter()
            .any(|((s, _), rel)| s == schema && rel.indexes.contains_key(name))
}
