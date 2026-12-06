use super::{
    apply_constraints,
    columns::{build_column, ReplayContext},
    resolve,
};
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
    ctx: &ReplayContext,
    tx: &mut super::columns::TxState,
    create: &SqlSchemaCreateTable,
    provenance: &SchemaProvenance,
) {
    let schema = if create.temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, create.table.schema.as_deref())
    };
    let key = (schema.clone(), create.table.name.clone());
    if create.if_not_exists
        && (resolve::schema_name_taken(state, Some(&ctx.views), &schema, &create.table.name)
            || ctx.blocks_conditional_create(state, &schema, create, provenance))
    {
        return;
    }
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
    if create.on_commit_drop {
        if tx.is_active() {
            tx.record_commit_drop(key, provenance.clone());
        } else {
            super::steps::drop_resolved_key(state, key, false, provenance);
        }
    } else {
        tx.clear_commit_drop(&key);
    }
}

pub(super) fn add_column(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    _table_if_exists: bool,
    if_not_exists: bool,
    column: &SqlSchemaColumnDef,
    constraints: &[SqlSchemaConstraintDef],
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
        } else if if_not_exists && !rel.coverage.columns.is_proven() {
            let reason = "ADD COLUMN IF NOT EXISTS cannot prove column absence on incomplete table";
            if !constraints.is_empty() {
                rel.coverage
                    .mark_unknown(SchemaCoverageCategory::Constraints, reason, provenance);
            }
            if constraints.iter().any(|constraint| {
                matches!(
                    constraint,
                    SqlSchemaConstraintDef::PrimaryKey { .. }
                        | SqlSchemaConstraintDef::Unique { .. }
                )
            }) {
                rel.coverage
                    .mark_unknown(SchemaCoverageCategory::Indexes, reason, provenance);
            }
            return false;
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
    _table_if_exists: bool,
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
    super::steps::drop_table(state, table, if_exists, cascade, provenance);
}
