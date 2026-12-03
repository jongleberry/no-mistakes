mod index;
use super::resolve;
use crate::schema_state::events::SqlSchemaConstraintDef;
use crate::schema_state::model::{SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::objects::{
    SchemaCheckConstraint, SchemaForeignKey, SchemaPrimaryKey, SchemaRelation,
    SchemaUniqueConstraint,
};
use crate::schema_state::SchemaState;
use index::insert_constraint_index;

pub(super) fn apply_to_key(
    state: &mut SchemaState,
    key: &(String, String),
    constraint: &SqlSchemaConstraintDef,
    fallback: &SchemaProvenance,
) {
    match constraint {
        SqlSchemaConstraintDef::PrimaryKey {
            name,
            columns,
            deferrable,
            include_columns,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            let cname = name
                .clone()
                .unwrap_or_else(|| index_backed_name(state, key, None, "pkey"));
            if let Some(rel) = state.relations.get_mut(key) {
                for pk_col in columns {
                    if let Some(col) = rel.columns.iter_mut().find(|c| &c.name == pk_col) {
                        col.nullable = false;
                    }
                }
                rel.primary_key = Some(SchemaPrimaryKey {
                    name: cname.clone(),
                    columns: columns.clone(),
                    provenance: prov.clone(),
                });
                insert_constraint_index(
                    rel,
                    &cname,
                    columns,
                    include_columns,
                    true,
                    !*deferrable,
                    &prov,
                );
            }
        }
        SqlSchemaConstraintDef::Unique {
            name,
            columns,
            deferrable,
            include_columns,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            let cname = name.clone().unwrap_or_else(|| {
                let parts = columns
                    .iter()
                    .chain(include_columns)
                    .map(String::as_str)
                    .collect::<Vec<_>>();
                index_backed_name(state, key, Some(&parts.join("_")), "key")
            });
            if let Some(rel) = state.relations.get_mut(key) {
                rel.unique_constraints.insert(
                    cname.clone(),
                    SchemaUniqueConstraint {
                        name: cname.clone(),
                        columns: columns.clone(),
                        provenance: prov.clone(),
                    },
                );
                insert_constraint_index(
                    rel,
                    &cname,
                    columns,
                    include_columns,
                    false,
                    !*deferrable,
                    &prov,
                );
            }
        }
        SqlSchemaConstraintDef::ForeignKey {
            name,
            columns,
            referenced_table,
            referenced_columns,
            on_delete,
            on_update,
            validated,
            deferrable,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            let Some((ref_schema, ref_table)) = resolve::relation_key(state, referenced_table)
            else {
                if let Some(rel) = state.relations.get_mut(key) {
                    rel.coverage.mark_unknown(
                        SchemaCoverageCategory::Constraints,
                        "foreign key target is absent from the visible schema state",
                        &prov,
                    );
                }
                return;
            };
            let ref_cols = if referenced_columns.is_empty() {
                state
                    .relations
                    .get(&(ref_schema.clone(), ref_table.clone()))
                    .and_then(|target| target.primary_key.as_ref().map(|pk| pk.columns.clone()))
                    .unwrap_or_default()
            } else {
                referenced_columns.clone()
            };
            if let Some(rel) = state.relations.get_mut(key) {
                let cname = name.clone().unwrap_or_else(|| {
                    super::names::allocate_generated_name(
                        &key.1,
                        Some(&columns.join("_")),
                        "fkey",
                        |candidate| constraint_name_taken(rel, candidate),
                    )
                });
                rel.foreign_keys.insert(
                    cname.clone(),
                    SchemaForeignKey {
                        name: cname,
                        columns: columns.clone(),
                        referenced_schema: ref_schema,
                        referenced_table: ref_table,
                        referenced_columns: ref_cols,
                        on_delete: on_delete.clone(),
                        on_update: on_update.clone(),
                        validated: *validated,
                        deferrable: *deferrable,
                        provenance: prov,
                    },
                );
            }
        }
        SqlSchemaConstraintDef::Check {
            name,
            column,
            definition,
            validated,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            if let Some(rel) = state.relations.get_mut(key) {
                let cname = name.clone().unwrap_or_else(|| {
                    super::names::allocate_generated_name(
                        &key.1,
                        column.as_deref(),
                        "check",
                        |candidate| constraint_name_taken(rel, candidate),
                    )
                });
                rel.check_constraints.insert(
                    cname.clone(),
                    SchemaCheckConstraint {
                        name: cname,
                        definition: definition.clone(),
                        validated: *validated,
                        provenance: prov,
                    },
                );
            }
        }
    }
}

fn index_backed_name(
    state: &SchemaState,
    key: &(String, String),
    columns: Option<&str>,
    label: &str,
) -> String {
    super::names::allocate_generated_name(&key.1, columns, label, |candidate| {
        resolve::schema_name_taken(state, &key.0, candidate)
            || state
                .relations
                .get(key)
                .is_some_and(|rel| constraint_name_taken(rel, candidate))
    })
}

fn constraint_name_taken(rel: &SchemaRelation, candidate: &str) -> bool {
    rel.check_constraints.contains_key(candidate)
        || rel.unique_constraints.contains_key(candidate)
        || rel.foreign_keys.contains_key(candidate)
        || rel
            .primary_key
            .as_ref()
            .is_some_and(|pk| pk.name == candidate)
}
