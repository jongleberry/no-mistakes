use super::super::alter::{inherited_additions, partition};
use super::{apply_constraints, build_column, resolve};
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaColumnDef, SqlSchemaConstraintDef};
use crate::schema_state::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
    SchemaState,
};

pub(in crate::schema_state::replay) struct AlterTarget<'a> {
    pub(in crate::schema_state::replay) table: &'a SqlQualifiedName,
    pub(in crate::schema_state::replay) if_exists: bool,
    pub(in crate::schema_state::replay) only: bool,
}

pub(in crate::schema_state::replay) fn add_column(
    state: &mut SchemaState,
    target: AlterTarget<'_>,
    if_not_exists: bool,
    column: &SqlSchemaColumnDef,
    constraints: &[SqlSchemaConstraintDef],
    provenance: &SchemaProvenance,
) -> bool {
    let AlterTarget {
        table,
        if_exists: table_if_exists,
        only,
    } = target;
    let Some(key) = resolve::relation_key(state, table) else {
        if !table_if_exists || !state.opaque_statements.is_empty() {
            let schema = resolve::creation_schema(state, table.schema.as_deref());
            let mut categories = vec![SchemaCoverageCategory::Columns];
            if !constraints.is_empty() {
                categories.push(SchemaCoverageCategory::Constraints);
            }
            if constraints.iter().any(|c| {
                matches!(
                    c,
                    SqlSchemaConstraintDef::PrimaryKey { .. }
                        | SqlSchemaConstraintDef::Unique { .. }
                )
            }) {
                categories.push(SchemaCoverageCategory::Indexes);
            }
            state.opaque_statements.push(OpaqueSchemaStatement {
                file: provenance.file.clone(),
                line: provenance.line,
                reason: "ALTER TABLE ADD COLUMN target table is not defined in replayed migrations"
                    .to_string(),
                target: Some((schema, table.name.clone())),
                categories,
            });
        }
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
            }
            return false;
        }
        rel.columns.push(built.clone());
    }
    if let Some(seq) = seq {
        state
            .sequences
            .insert((seq.schema.clone(), seq.name.clone()), seq);
    }
    if !only {
        inherited_additions::add_column(state, &key, built);
    }
    true
}

pub(in crate::schema_state::replay) fn add_constraint(
    state: &mut SchemaState,
    target: AlterTarget<'_>,
    constraint: &SqlSchemaConstraintDef,
    provenance: &SchemaProvenance,
) {
    let AlterTarget {
        table,
        if_exists: table_if_exists,
        only,
    } = target;
    let Some(key) = resolve::relation_key(state, table) else {
        if !table_if_exists || !state.opaque_statements.is_empty() {
            let schema = resolve::creation_schema(state, table.schema.as_deref());
            let categories = match constraint {
                SqlSchemaConstraintDef::PrimaryKey { .. }
                | SqlSchemaConstraintDef::Unique { .. } => vec![
                    SchemaCoverageCategory::Constraints,
                    SchemaCoverageCategory::Indexes,
                ],
                _ => vec![SchemaCoverageCategory::Constraints],
            };
            state.opaque_statements.push(OpaqueSchemaStatement {
                file: provenance.file.clone(),
                line: provenance.line,
                reason:
                    "ALTER TABLE ADD CONSTRAINT target table is not defined in replayed migrations"
                        .to_string(),
                target: Some((schema, table.name.clone())),
                categories,
            });
        }
        return;
    };
    let merging_check = matches!(constraint, SqlSchemaConstraintDef::Check { name: Some(name), .. }
        if state.relations[&key].check_constraints.contains_key(name));
    let Some(name) = apply_constraints::apply_to_key(state, &key, constraint, provenance) else {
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
