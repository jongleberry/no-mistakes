use super::super::{possible_tables, resolve};
use super::Kind;
use crate::schema_state::SqlQualifiedName;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState,
    SqlSchemaTableMutation as Mutation,
};

pub(in crate::schema_state::replay) fn mark_opaque_partition(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    let Kind::OpaqueAlter {
        table,
        partition: Some(partition),
        attaches_partition,
        reason,
        ..
    } = kind
    else {
        return;
    };
    let mut bindings = super::super::possible_tables::bindings(state, partition);
    if bindings.is_empty() {
        bindings.push((
            super::super::resolve::creation_schema(state, partition.schema.as_deref()),
            partition.name.clone(),
        ));
    }
    if !*attaches_partition {
        let parents = possible_tables::bindings(state, partition);
        for child in possible_tables::bindings(state, table) {
            if let Some(relation) = state.relations.get_mut(&child) {
                relation.allow_detached_replacement(&parents);
            }
        }
    }
    if *attaches_partition {
        let parents = super::super::possible_tables::bindings(state, table);
        for child in &bindings {
            let target = SqlQualifiedName {
                schema: Some(child.0.clone()),
                name: child.1.clone(),
            };
            let known =
                state.relations.contains_key(child) || state.possible_tables.contains_key(child);
            if !known
                && (partition.schema.is_none()
                    || super::super::apply_table::is_proven_absent(state, &target))
            {
                continue;
            }
            state
                .possible_tables
                .entry(child.clone())
                .or_default()
                .extend(parents.iter().cloned());
        }
    }
    for (schema, name) in bindings {
        super::coverage::mark_partition_change(
            state,
            &SqlQualifiedName {
                schema: Some(schema),
                name,
            },
            &[
                Cat::Partitions,
                Cat::Indexes,
                Cat::Constraints,
                Cat::Columns,
                Cat::Triggers,
            ],
            reason,
            provenance,
        );
    }
}

pub(in crate::schema_state::replay) fn scope_conditional_attachment(
    state: &mut SchemaState,
    kind: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    let Kind::AlterTable {
        table,
        if_exists,
        only,
        mutation:
            mutation @ Mutation::AttachPartition {
                partition,
                conditional: true,
                ..
            },
    } = kind
    else {
        return false;
    };
    let parent = proven_binding(state, table);
    if parent.is_some() && proven_binding(state, partition).is_some() {
        return false;
    }
    let reason = "conditional ALTER TABLE statement may execute";
    let opaque = Kind::OpaqueAlter {
        table: table.clone(),
        if_exists: *if_exists,
        only: *only,
        categories: mutation.affected_categories(),
        reason: reason.to_owned(),
        partition: Some(partition.clone()),
        attaches_partition: true,
        invalidate_incoming_foreign_keys: false,
        rename_target: None,
        displaced_columns: Vec::new(),
        introduced_column: None,
        preserves_namespace: false,
    };
    if let Some(parent) = parent {
        // The target may be external or shadowed while the parent's local shape is known.
        resolve::mark_resolved_gap(state, parent, &[Cat::Partitions], reason, provenance);
        mark_opaque_partition(state, &opaque, provenance);
    } else if !possible_tables::invalidate_shadowed_target(state, &opaque, provenance) {
        possible_tables::opaque_alter(state, &opaque, provenance);
    }
    true
}

fn proven_binding(state: &SchemaState, name: &SqlQualifiedName) -> Option<(String, String)> {
    let key = resolve::relation_key(state, name)?;
    (possible_tables::bindings(state, name).first() == Some(&key)
        && !state.possibly_removed_tables.contains(&key))
    .then_some(key)
}

pub(in crate::schema_state::replay) fn allow_detached_replacement(
    state: &mut SchemaState,
    child: &(String, String),
    parent: &SqlQualifiedName,
) {
    if state.relations[child].possible_replacements.is_empty() {
        return;
    }
    let candidates = possible_tables::bindings(state, parent);
    state
        .relations
        .get_mut(child)
        .expect("retained child")
        .allow_detached_replacement(&candidates);
}
