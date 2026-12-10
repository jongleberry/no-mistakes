use super::{apply_constraints, resolve, scope};
use crate::schema_state::{
    ConstraintGuard, SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaConstraintDef,
};

pub(super) fn constraint_missing(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    only: bool,
    constraint: &SqlSchemaConstraintDef,
    guard: &ConstraintGuard,
    provenance: &SchemaProvenance,
) -> bool {
    let categories = constraint.affected_categories();
    let Some(key) = resolve::relation_key(state, table) else {
        scope::mark_table_change(
            state,
            table,
            only,
            &categories,
            "constraint existence guard target is unresolved",
            provenance,
        );
        return false;
    };
    let name = constraint
        .name()
        .expect("only named constraints match existence guards");
    let target = &state.relations[&key];
    let same_lookup = (guard.catalog_qualified || bare_constraint_catalog_is_visible(state))
        && guard.relation.as_ref().is_none_or(|relation| {
            resolve::regclass_relation_key(state, relation).as_ref() == Some(&key)
        });
    if same_lookup
        && apply_constraints::constraint_name_taken(target, name)
        && target.coverage.constraints.is_proven()
    {
        return false;
    }
    if same_lookup && can_prove_absent(state, target, name, guard) {
        return true;
    }
    scope::mark_table_change(
        state,
        table,
        only,
        &categories,
        "constraint existence guard cannot prove which definition exists",
        provenance,
    );
    false
}

fn bare_constraint_catalog_is_visible(state: &SchemaState) -> bool {
    const CATALOG: &str = "pg_constraint";
    let path = resolve::effective_search_path(state);
    // PostgreSQL searches pg_catalog ahead of ordinary schemas unless placed explicitly.
    let explicit_catalog = path.iter().any(|schema| schema == "pg_catalog");
    path.iter()
        .take_while(|schema| schema.as_str() != "pg_catalog")
        .filter(|schema| explicit_catalog || schema.as_str() == "pg_temp")
        .all(|schema| {
            !resolve::schema_name_taken(state, schema, CATALOG)
                && !state
                    .possible_tables
                    .contains_key(&(schema.clone(), CATALOG.to_owned()))
                && !super::possible_tables::may_have_untracked_binding(state, schema, CATALOG)
        })
}

fn can_prove_absent(
    state: &SchemaState,
    target: &crate::schema_state::SchemaRelation,
    name: &str,
    guard: &ConstraintGuard,
) -> bool {
    let absent = |relation: &crate::schema_state::SchemaRelation| {
        relation.coverage.constraints.is_proven() && !constraint_name_taken(relation, name)
    };
    match &guard.relation {
        Some(_) => absent(target),
        None => {
            state.relations.values().all(absent)
                && !state.opaque_statements.iter().any(|statement| {
                    statement
                        .categories
                        .contains(&crate::schema_state::SchemaCoverageCategory::Constraints)
                })
        }
    }
}

fn constraint_name_taken(relation: &crate::schema_state::SchemaRelation, name: &str) -> bool {
    // An unnamed NOT NULL can acquire this suffix on PostgreSQL 18, including after a collision.
    let could_be_generated = name
        .rsplit_once("_not_null")
        .is_some_and(|(prefix, suffix)| {
            prefix.contains('_') && suffix.bytes().all(|byte| byte.is_ascii_digit())
        });
    apply_constraints::constraint_name_taken(relation, name)
        || relation.columns.iter().any(|column| {
            !column.nullable
                && column
                    .not_null_name
                    .as_deref()
                    .map_or(could_be_generated, |explicit| explicit == name)
        })
}
