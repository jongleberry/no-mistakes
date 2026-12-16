pub(super) mod checks;
mod index;
mod names;
mod primary_key;
mod validation;
use super::{names::namespace_is_uncertain, resolve};
use crate::schema_state::objects::{
    SchemaCheckConstraint, SchemaForeignKey, SchemaRelation, SchemaUniqueConstraint,
};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlSchemaConstraintDef};
pub(super) use checks::check_definition;
use checks::insert_check;
use index::{insert_constraint_index, ConstraintIndex};
pub(super) use names::constraint_name_taken;
use names::index_backed_name;
pub(super) use validation::validate;
pub(super) fn apply_to_key(
    state: &mut SchemaState,
    key: &(String, String),
    constraint: &SqlSchemaConstraintDef,
    fallback: &SchemaProvenance,
    unknown_path: bool,
) -> Option<String> {
    use sqlparser::ast::ConstraintReferenceMatchKind as MatchKind;
    match constraint {
        SqlSchemaConstraintDef::PrimaryKey { .. } => {
            primary_key::apply(state, key, constraint, fallback)
        }
        SqlSchemaConstraintDef::Unique {
            name,
            columns,
            nulls_not_distinct,
            deferrable,
            include_columns,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            let name_uncertain = name.is_none() && namespace_is_uncertain(state, &key.0);
            let cname = name.clone().unwrap_or_else(|| {
                let parts = columns
                    .iter()
                    .chain(include_columns)
                    .map(String::as_str)
                    .collect::<Vec<_>>();
                index_backed_name(state, key, Some(&parts.join("_")), "key")
            });
            {
                let creation_order = state.allocate_index_order();
                let rel = state.relations.get_mut(key).expect("known table");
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
                    ConstraintIndex {
                        columns,
                        include_columns,
                        primary: false,
                        immediate: !*deferrable,
                        nulls_not_distinct: *nulls_not_distinct,
                        creation_order,
                        name_uncertain,
                    },
                    &prov,
                );
                state.sync_relation_namespace(key);
                Some(cname)
            }
        }
        SqlSchemaConstraintDef::ForeignKey {
            name,
            columns,
            referenced_table,
            referenced_columns,
            match_kind,
            on_delete,
            on_update,
            validated,
            deferrable,
            initially_deferred,
            line,
        } => {
            let prov = SchemaProvenance::new(fallback.file.clone(), *line);
            let Some(((ref_schema, ref_table), ref_cols)) =
                super::dependencies::reference_columns(state, referenced_table, referenced_columns)
            else {
                super::dependencies::mark_unknown_reference(state, key, &prov);
                return None;
            };
            let rel = state.relations.get_mut(key).expect("known table");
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
                    name: cname.clone(),
                    columns: columns.clone(),
                    referenced_schema: ref_schema,
                    referenced_table: ref_table,
                    referenced_columns: ref_cols,
                    implicit_primary: referenced_columns.is_empty(),
                    match_kind: (*match_kind != MatchKind::Simple).then_some(*match_kind),
                    partition_of: None,
                    on_delete: on_delete.clone(),
                    on_update: on_update.clone(),
                    validated: *validated,
                    deferrable: *deferrable,
                    initially_deferred: *initially_deferred,
                    provenance: prov,
                },
            );
            Some(cname)
        }
        SqlSchemaConstraintDef::Check {
            name,
            column,
            expression,
            no_inherit,
            validated,
            line,
        } => {
            let mut prov = SchemaProvenance::new(fallback.file.clone(), *line);
            prov.varchar_binding.clone_from(&fallback.varchar_binding);
            {
                let catalog_first = !unknown_path && state.catalog_first();
                let domain_casts =
                    super::columns::domain_casts(state, [expression.as_ref()], unknown_path);
                let rel = state.relations.get_mut(key).expect("known table");
                let cname = name.clone().unwrap_or_else(|| {
                    super::names::allocate_generated_name(
                        &key.1,
                        column.as_deref(),
                        "check",
                        |candidate| constraint_name_taken(rel, candidate),
                    )
                });
                insert_check(
                    rel,
                    SchemaCheckConstraint {
                        possibly_dropped: false,
                        catalog_first,
                        name: cname.clone(),
                        definition: check_definition(expression, *no_inherit),
                        expression: Some(expression.clone()),
                        no_inherit: *no_inherit,
                        local: true,
                        inheritance_count: 0,
                        validated: *validated,
                        provenance: prov,
                        expression_provenance: None,
                        domain_casts,
                    },
                );
                Some(cname)
            }
        }
    }
}
