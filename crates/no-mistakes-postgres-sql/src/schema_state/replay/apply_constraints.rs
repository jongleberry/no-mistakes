use super::resolve;
use crate::schema_state::events::SqlSchemaConstraintDef;
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::objects::{
    SchemaCheckConstraint, SchemaForeignKey, SchemaIndex, SchemaIndexKey, SchemaPrimaryKey,
    SchemaRelation, SchemaUniqueConstraint,
};
use crate::schema_state::SchemaState;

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
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            let cname = name.clone().unwrap_or_else(|| format!("{}_pkey", key.1));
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
                insert_constraint_index(rel, &cname, columns, true, !*deferrable, &prov);
            }
        }
        SqlSchemaConstraintDef::Unique {
            name,
            columns,
            deferrable,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            if let Some(rel) = state.relations.get_mut(key) {
                let cname = name.clone().unwrap_or_else(|| {
                    unique_constraint_name(rel, &format!("{}_{}_key", key.1, columns.join("_")))
                });
                rel.unique_constraints.insert(
                    cname.clone(),
                    SchemaUniqueConstraint {
                        name: cname.clone(),
                        columns: columns.clone(),
                        provenance: prov.clone(),
                    },
                );
                insert_constraint_index(rel, &cname, columns, false, !*deferrable, &prov);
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
            let (ref_schema, ref_table) = resolve::relation_key(state, referenced_table);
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
                    unique_constraint_name(rel, &format!("{}_{}_fkey", key.1, columns.join("_")))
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
                    let base = match column {
                        Some(col) => format!("{}_{col}_check", key.1),
                        None => format!("{}_check", key.1),
                    };
                    unique_constraint_name(rel, &base)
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

fn unique_constraint_name(rel: &SchemaRelation, base: &str) -> String {
    let taken = |candidate: &str| {
        rel.check_constraints.contains_key(candidate)
            || rel.unique_constraints.contains_key(candidate)
            || rel.foreign_keys.contains_key(candidate)
            || rel
                .primary_key
                .as_ref()
                .is_some_and(|pk| pk.name == candidate)
    };
    if !taken(base) {
        return base.to_string();
    }
    let mut suffix = 1usize;
    loop {
        let candidate = format!("{base}{suffix}");
        if !taken(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn insert_constraint_index(
    rel: &mut SchemaRelation,
    name: &str,
    columns: &[String],
    primary: bool,
    immediate: bool,
    provenance: &SchemaProvenance,
) {
    let keys = columns
        .iter()
        .map(|col| SchemaIndexKey {
            column: Some(col.clone()),
            expression: col.clone(),
            opclass: None,
            descending: false,
            nulls_first: false,
            ordering_supported: true,
        })
        .collect();
    rel.indexes.insert(
        name.to_string(),
        SchemaIndex {
            name: name.to_string(),
            access_method: "btree".to_string(),
            unique: true,
            primary,
            constraint_backed: true,
            immediate,
            keys,
            include_columns: Vec::new(),
            predicate: None,
            definition: format!(
                "CREATE UNIQUE INDEX {} ON {}.{} USING btree ({})",
                name,
                rel.schema,
                rel.name,
                columns.join(", ")
            ),
            provenance: provenance.clone(),
        },
    );
}
