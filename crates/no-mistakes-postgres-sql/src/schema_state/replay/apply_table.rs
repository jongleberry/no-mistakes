use super::{apply_constraints, columns::build_column, resolve};
use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaColumnDef, SqlSchemaConstraintDef, SqlSchemaCreateTable,
};
use crate::schema_state::model::{
    RelationCoverage, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
};
use crate::schema_state::objects::SchemaRelation;
use crate::schema_state::SchemaState;
use std::collections::BTreeMap;

pub(super) fn create_table(
    state: &mut SchemaState,
    create: &SqlSchemaCreateTable,
    provenance: &SchemaProvenance,
) {
    let schema = if create.temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, create.table.schema.as_deref())
    };
    let key = (schema.clone(), create.table.name.clone());
    if create.if_not_exists && resolve::schema_name_taken(state, &schema, &create.table.name) {
        return;
    }
    let partition_of = create
        .partition_of
        .as_ref()
        .map(|parent| resolve::relation_key(state, parent));
    let inherited_from = create
        .inherits
        .iter()
        .map(|parent| resolve::relation_key(state, parent))
        .collect();
    let mut coverage = RelationCoverage::proven();
    if !create.opaque_categories.is_empty() {
        let reason = create
            .opaque_column_reason
            .as_deref()
            .unwrap_or("table definitions are not statically enumerated");
        for category in &create.opaque_categories {
            coverage.mark_unknown(*category, reason, provenance);
        }
    }
    if let Some(parent_key) = &partition_of {
        if let Some(parent) = state.relations.get(parent_key) {
            if !parent.coverage.triggers.is_proven() {
                coverage.triggers = parent.coverage.triggers.clone();
            }
        }
    }
    let mut columns = Vec::with_capacity(create.columns.len());
    for col in &create.columns {
        let (built, seq) = build_column(state, &schema, &create.table.name, col, provenance);
        columns.push(built);
        if let Some(seq) = seq {
            state
                .sequences
                .insert((seq.schema.clone(), seq.name.clone()), seq);
        }
    }
    state.relations.insert(
        key.clone(),
        SchemaRelation {
            schema,
            name: create.table.name.clone(),
            kind: if create.partitioned {
                SchemaRelationKind::PartitionedTable
            } else {
                SchemaRelationKind::Table
            },
            temporary: create.temporary,
            partition_of,
            inherited_from,
            partition_key: create.partition_key.clone(),
            comment: None,
            comment_provenance: None,
            columns,
            primary_key: None,
            unique_constraints: BTreeMap::new(),
            foreign_keys: BTreeMap::new(),
            check_constraints: BTreeMap::new(),
            indexes: BTreeMap::new(),
            coverage,
            provenance: provenance.clone(),
        },
    );
    for constraint in &create.constraints {
        if !matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
            apply_constraints::apply_to_key(state, &key, constraint, provenance);
        }
    }
    for constraint in &create.constraints {
        if matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
            apply_constraints::apply_to_key(state, &key, constraint, provenance);
        }
    }
}

pub(super) fn add_column(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    table_if_exists: bool,
    if_not_exists: bool,
    column: &SqlSchemaColumnDef,
    constraints: &[SqlSchemaConstraintDef],
    provenance: &SchemaProvenance,
) {
    let key = resolve::relation_key(state, table);
    if !state.relations.contains_key(&key) {
        let _ = table_if_exists;
        return;
    }
    let (built, seq) = build_column(state, &key.0, &key.1, column, provenance);
    if let Some(rel) = state.relations.get_mut(&key) {
        if rel
            .columns
            .iter()
            .any(|existing| existing.name == built.name)
        {
            if if_not_exists {
                return;
            }
        } else {
            rel.columns.push(built);
        }
    }
    if let Some(seq) = seq {
        state
            .sequences
            .insert((seq.schema.clone(), seq.name.clone()), seq);
    }
    for constraint in constraints {
        apply_constraints::apply_to_key(state, &key, constraint, provenance);
    }
}

pub(super) fn add_constraint(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    _table_if_exists: bool,
    constraint: &SqlSchemaConstraintDef,
    provenance: &SchemaProvenance,
) {
    let key = resolve::relation_key(state, table);
    if state.relations.contains_key(&key) {
        apply_constraints::apply_to_key(state, &key, constraint, provenance);
    }
}

pub(super) fn drop_table(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    _if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let key = resolve::relation_key(state, table);
    if !state.relations.contains_key(&key) {
        if cascade {
            resolve::apply_opaque(
                state,
                None,
                &SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
        }
        return;
    }
    let dropped = if cascade {
        resolve::descendant_closure(state, key)
    } else {
        vec![key]
    };
    for rel_key in &dropped {
        state.relations.remove(rel_key);
    }
    state.sequences.retain(|_, seq| {
        seq.owned_by
            .as_ref()
            .is_none_or(|(s, t, _)| !dropped.iter().any(|(ds, dt)| ds == s && dt == t))
    });
    if cascade {
        for rel in state.relations.values_mut() {
            rel.foreign_keys.retain(|_, fk| {
                !dropped
                    .iter()
                    .any(|(ds, dt)| ds == &fk.referenced_schema && dt == &fk.referenced_table)
            });
        }
    }
}
