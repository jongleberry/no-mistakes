use super::super::alter::{inherited_additions, partition};
use super::{apply_constraints, build_column, resolve};
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaColumnDef, SqlSchemaConstraintDef};
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind, SchemaState,
};

pub(in crate::schema_state::replay) struct AddColumnOptions {
    pub(in crate::schema_state::replay) only: bool,
    pub(in crate::schema_state::replay) if_not_exists: bool,
    pub(in crate::schema_state::replay) unknown_path: bool,
}

pub(in crate::schema_state::replay) fn add_column(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    column: &SqlSchemaColumnDef,
    constraints: &[SqlSchemaConstraintDef],
    provenance: &SchemaProvenance,
    options: AddColumnOptions,
) -> bool {
    let AddColumnOptions {
        only,
        if_not_exists,
        unknown_path,
    } = options;
    let Some(key) = resolve::relation_key(state, table) else {
        return false;
    };
    let (built, seq) = build_column(state, &key.0, &key.1, column, provenance, unknown_path);
    let rel = &state.relations[&key];
    let present = rel
        .columns
        .iter()
        .any(|existing| existing.name == built.name);
    // Below, both leave the recorded columns without this one.
    if built.generated.is_some() && !rel.coverage.columns.is_proven() && (present || if_not_exists)
    {
        resolve::lose_generated_columns(state, &key, provenance);
    }
    if let Some(rel) = state.relations.get_mut(&key) {
        if present {
            if if_not_exists {
                return false;
            }
            return true;
        }
        if if_not_exists && !rel.coverage.columns.is_proven() {
            let reason = "ADD COLUMN IF NOT EXISTS cannot prove column absence on incomplete table";
            if !constraints.is_empty() {
                rel.coverage
                    .mark_unknown(SchemaCoverageCategory::Constraints, reason, provenance);
            }
            if constraints.iter().any(|c| {
                matches!(
                    c,
                    SqlSchemaConstraintDef::PrimaryKey { .. }
                        | SqlSchemaConstraintDef::Unique { .. }
                )
            }) {
                rel.coverage
                    .mark_unknown(SchemaCoverageCategory::Indexes, reason, provenance);
                state.sync_relation_namespace(&key);
            }
            return false;
        }
        rel.columns.push(built.clone());
    }
    if let Some(seq) = seq {
        state.insert_replayed_sequence(seq);
    }
    if !only {
        inherited_additions::add_column(state, &key, built);
    }
    true
}

pub(in crate::schema_state::replay) fn add_constraint(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    only: bool,
    constraint: &SqlSchemaConstraintDef,
    provenance: &SchemaProvenance,
    unknown_path: bool,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        return;
    };
    let merging_check = matches!(constraint, SqlSchemaConstraintDef::Check { name: Some(name), .. }
        if state.relations[&key].check_constraints.contains_key(name));
    let Some(name) =
        apply_constraints::apply_to_key(state, &key, constraint, provenance, unknown_path)
    else {
        if matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. })
            && state.relations[&key].kind == SchemaRelationKind::PartitionedTable
        {
            partition::invalidate_partition_foreign_keys(state, &key, provenance);
        }
        return;
    };
    if only || merging_check {
        return;
    }
    if let SqlSchemaConstraintDef::PrimaryKey { columns, .. } = constraint {
        inherited_additions::propagate_not_null(state, &key, columns);
    }
    let relation = &state.relations[&key];
    match constraint {
        SqlSchemaConstraintDef::PrimaryKey { .. } | SqlSchemaConstraintDef::Unique { .. }
            if relation.kind == SchemaRelationKind::PartitionedTable =>
        {
            partition::propagate_index(state, &key, &name, provenance);
        }
        SqlSchemaConstraintDef::ForeignKey { .. }
            if relation.kind == SchemaRelationKind::PartitionedTable =>
        {
            partition::propagate_foreign_key(state, &key, &name, provenance);
        }
        SqlSchemaConstraintDef::Check {
            no_inherit: false, ..
        } => {
            let check = relation.check_constraints[&name].clone();
            inherited_additions::add_check(state, &key, check, provenance);
        }
        _ => {}
    }
}
