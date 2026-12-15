mod targets;
use super::{apply_constraints, resolve, scope};
use crate::schema_state::SqlSchemaEventKind as Kind;
use crate::schema_state::{
    CatalogGuardBinding, SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState,
};
pub(super) use targets::{
    record_unresolved_index, unresolved_column_target, update_fresh_schemas_and_check_skip,
};

pub(super) fn skip_event(
    state: &mut SchemaState,
    event: &Kind,
    unknown_path: bool,
    provenance: &SchemaProvenance,
) -> bool {
    match event {
        Kind::AddConstraint {
            table,
            table_if_exists: true,
            guard: Some(guard),
            ..
        } if !unknown_path || table.schema.is_some() => {
            guard.relation.is_none() && super::apply_table::is_proven_absent(state, table)
        }
        Kind::CreateIndex(index)
            if index.catalog_guard == Some(CatalogGuardBinding::SearchPath)
                && (unknown_path || !bare_catalog_is_visible(state, "pg_indexes")) =>
        {
            let native_noop = index.if_not_exists
                && resolve::relation_key(state, &index.table)
                    .zip(index.name.as_ref())
                    .is_some_and(|(key, name)| proven_occupied_name(state, &key.0, &name.name));
            if !native_noop {
                scope::mark_index_change(
                    state,
                    &index.table,
                    index.only,
                    "index existence guard may read a shadowed catalog",
                    provenance,
                );
            }
            true
        }
        _ => false,
    }
}

pub(super) fn proven_occupied_name(state: &SchemaState, schema: &str, name: &str) -> bool {
    let key = (schema.to_owned(), name.to_owned());
    if state.relations.get(&key).is_some_and(|relation| {
        !state.possibly_removed_tables.contains(&key)
            && relation
                .view
                .as_ref()
                .is_none_or(|view| view.has_proven_presence())
            && (relation.coverage.columns.is_proven() || relation.coverage.partitions.is_proven())
    }) {
        return true;
    }
    if schema != "pg_temp"
        && state.sequences.get(&key).is_some_and(|sequence| {
            !sequence.name_uncertain
                && sequence.owned_by.as_ref().is_none_or(|(owner, table, _)| {
                    state
                        .relation(owner, table)
                        .is_some_and(|relation| relation.coverage.columns.is_proven())
                })
                && !state
                    .opaque_statements
                    .iter()
                    .any(|gap| gap.target.is_none() && gap.categories.contains(&Cat::Columns))
        })
    {
        return true;
    }
    resolve::schema_relations(state, schema).any(|relation| {
        relation
            .indexes
            .get(name)
            .is_some_and(|index| index.proven && !index.name_uncertain)
    })
}

pub(super) fn constraint_missing(
    state: &mut SchemaState,
    event: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    let Kind::AddConstraint {
        table,
        only,
        constraint,
        guard: Some(guard),
        ..
    } = event
    else {
        unreachable!("only guarded additions use constraint lookup");
    };
    let categories = constraint.affected_categories();
    let Some(key) = resolve::relation_key(state, table) else {
        scope::mark_table_change(
            state,
            table,
            *only,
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
    let same_lookup = (guard.catalog_qualified || bare_catalog_is_visible(state, "pg_constraint"))
        && guard.relation.as_ref().is_none_or(|relation| {
            resolve::regclass_relation_key(state, relation).as_ref() == Some(&key)
        });
    if same_lookup && known_constraint(target, name) {
        return false;
    }
    // Global pg_constraint lookups also see domain and other non-table constraints.
    if same_lookup
        && guard.relation.is_some()
        && can_prove_absent(target, name)
        && !targets::untracked_target_may_shadow(state, table, &key.0)
    {
        return true;
    }
    scope::mark_table_change(
        state,
        table,
        *only,
        &categories,
        "constraint existence guard cannot prove which definition exists",
        provenance,
    );
    false
}

pub(super) fn bare_catalog_is_visible(state: &SchemaState, catalog: &str) -> bool {
    let path = resolve::effective_search_path(state);
    // PostgreSQL searches pg_catalog ahead of ordinary schemas unless placed explicitly.
    let explicit_catalog = path.iter().any(|schema| schema == "pg_catalog");
    path.iter()
        .take_while(|schema| schema.as_str() != "pg_catalog")
        .filter(|schema| explicit_catalog || schema.as_str() == "pg_temp")
        .all(|schema| {
            !resolve::schema_name_taken(state, schema, catalog)
                && !state
                    .possible_tables
                    .contains_key(&(schema.clone(), catalog.to_owned()))
                && !super::possible_tables::may_have_untracked_binding(state, schema, catalog)
        })
}

fn known_constraint(relation: &crate::schema_state::SchemaRelation, name: &str) -> bool {
    (relation.coverage.constraints.is_proven()
        && apply_constraints::constraint_name_taken(relation, name)
        && relation
            .indexes
            .get(name)
            .is_none_or(|index| !index.constraint_backed || !index.name_uncertain))
        || (relation.coverage.triggers.is_proven()
            && relation
                .triggers
                .get(name)
                .is_some_and(|trigger| trigger.syntax().is_constraint))
}

fn can_prove_absent(relation: &crate::schema_state::SchemaRelation, name: &str) -> bool {
    relation.coverage.constraints.is_proven()
        && relation.coverage.triggers.is_proven()
        && !apply_constraints::constraint_name_taken(relation, name)
        && !relation
            .indexes
            .values()
            .any(|index| index.constraint_backed && index.name_uncertain)
        && !could_be_not_null(relation, name)
}

pub(in crate::schema_state::replay) fn could_be_generated_not_null(name: &str) -> bool {
    // An unnamed NOT NULL can acquire this suffix on PostgreSQL 18, including after a collision.
    name.rsplit_once("_not_null")
        .is_some_and(|(prefix, suffix)| {
            prefix.contains('_') && suffix.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn could_be_not_null(relation: &crate::schema_state::SchemaRelation, name: &str) -> bool {
    let could_be_generated = could_be_generated_not_null(name);
    relation.columns.iter().any(|column| {
        !column.nullable
            && column
                .not_null_name
                .as_deref()
                .map_or(could_be_generated, |explicit| explicit == name)
    })
}
