use super::{apply_constraints, columns::build_column, resolve};
use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaColumnDef, SqlSchemaConstraintDef, SqlSchemaCreateTable,
};
use crate::schema_state::model::{
    RelationCoverage, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
};
use crate::schema_state::{objects::SchemaRelation, SchemaState};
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
    state.dropped_tables.remove(&key);
    let partition_of = create
        .partition_of
        .as_ref()
        .and_then(|parent| resolve::relation_key(state, parent));
    let inherited_from = create
        .inherits
        .iter()
        .filter_map(|parent| resolve::relation_key(state, parent))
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
    if create.partition_of.is_some() && partition_of.is_none() {
        coverage.mark_unknown(
            SchemaCoverageCategory::Triggers,
            "PARTITION OF parent is not replayed",
            provenance,
        );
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
    if_not_exists: bool,
    column: &SqlSchemaColumnDef,
    provenance: &SchemaProvenance,
) -> bool {
    let Some(key) = resolve::relation_key(state, table) else {
        return false;
    };
    let (built, seq) = build_column(state, &key.0, &key.1, column, provenance);
    if let Some(rel) = state.relations.get_mut(&key) {
        if rel
            .columns
            .iter()
            .any(|existing| existing.name == built.name)
        {
            if if_not_exists {
                return false;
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
    true
}

pub(super) fn add_constraint(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    constraint: &SqlSchemaConstraintDef,
    provenance: &SchemaProvenance,
) {
    if let Some(key) = resolve::relation_key(state, table) {
        apply_constraints::apply_to_key(state, &key, constraint, provenance);
    }
}

pub(super) fn drop_table(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        if let Some(schema) = table.schema.as_ref().filter(|schema| *schema != "pg_temp") {
            state
                .dropped_tables
                .insert((schema.clone(), table.name.clone()), provenance.clone());
        }
        if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
            resolve::apply_opaque(
                state,
                None,
                &SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
        }
        return;
    };
    // Partitions have an automatic dependency on the parent and are always dropped.
    // Inheritance children are dropped only with CASCADE.
    let dropped = resolve::descendant_closure(state, key, cascade);
    for rel_key in &dropped {
        state.relations.remove(rel_key);
        if rel_key.0 != "pg_temp" {
            state
                .dropped_tables
                .insert(rel_key.clone(), provenance.clone());
        }
    }
    super::dependencies::remove_owned_sequences(state, &dropped);
    if cascade {
        super::dependencies::invalidate_expression_dependencies(
            state,
            "DROP TABLE CASCADE may remove dependent expressions",
            provenance,
        );
        for rel in state.relations.values_mut() {
            rel.foreign_keys.retain(|_, fk| {
                !dropped
                    .iter()
                    .any(|(ds, dt)| ds == &fk.referenced_schema && dt == &fk.referenced_table)
            });
        }
    }
}
