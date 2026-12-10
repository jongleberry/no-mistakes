use super::{resolve, scope, steps};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaEventKind as Kind,
};
use std::collections::BTreeSet;

pub(super) fn record_create(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    inherits: &[SqlQualifiedName],
    partition_of: Option<&SqlQualifiedName>,
    categories: &[Cat],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let schema = resolve::creation_schema(state, table.schema.as_deref());
    let target = SqlQualifiedName {
        schema: Some(schema.clone()),
        name: table.name.clone(),
    };
    let parents: BTreeSet<_> = inherits
        .iter()
        .filter_map(|parent| resolve::relation_key(state, parent))
        .collect();
    state
        .possible_tables
        .entry((schema, table.name.clone()))
        .or_default()
        .extend(parents);
    resolve::apply_scoped_opaque(state, &target, categories, reason, provenance);
    if let Some(parent) = partition_of {
        resolve::apply_scoped_opaque(state, parent, &[Cat::Partitions], reason, provenance);
    }
}

/// A possible earlier table in the path can divert a later mutation from its known target.
pub(super) fn invalidate_shadowed_target(
    state: &mut SchemaState,
    event: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    let rename = rename_parts(event);
    let definite_rename = rename.is_some() && matches!(event, Kind::AlterTable { .. });
    let Some(name) = steps::unqualified_target_name(event) else {
        if let Some((table, new)) = rename {
            if let Some(schema) = &table.schema {
                let key = (schema.clone(), table.name.clone());
                if state.possible_tables.contains_key(&key) && !state.relations.contains_key(&key) {
                    record_rename(state, [key.clone()], new, provenance);
                    if definite_rename {
                        state.possible_tables.remove(&key);
                        super::apply_table::record_unresolved_rename(
                            state, table, false, new, provenance,
                        );
                    }
                    return true;
                }
            }
        }
        return false;
    };
    let mut possible = Vec::new();
    let mut earlier_binding_proven_absent = true;
    for schema in resolve::effective_search_path(state) {
        if possible.is_empty() && may_have_untracked_binding(state, &schema, name) {
            earlier_binding_proven_absent = false;
        }
        let key = (schema.clone(), name.to_owned());
        if state.relations.contains_key(&key) {
            if possible.is_empty() {
                return false;
            }
            if let Some((_, new)) = rename {
                // Preserve both destinations when either binding can receive the rename.
                record_rename(
                    state,
                    possible.iter().cloned().chain([key.clone()]),
                    new,
                    provenance,
                );
            }
            if earlier_binding_proven_absent
                && (matches!(event, Kind::DropTable { .. }) || definite_rename)
            {
                state.possible_tables.remove(&possible[0]);
            }
            let target = SqlQualifiedName {
                schema: Some(schema),
                name: name.to_owned(),
            };
            let reason = "statement target may be shadowed by a conditionally created table";
            scope::mark_table_change(
                state,
                &target,
                false,
                &steps::affected_categories(event),
                reason,
                provenance,
            );
            if matches!(event, Kind::DropTable { .. })
                || matches!(event, Kind::AlterTable { mutation, .. } if mutation.may_change_incoming_foreign_keys())
            {
                super::dependencies::invalidate_referencing_constraints(
                    state,
                    Some(key),
                    reason,
                    provenance,
                );
            }
            return true;
        }
        if state.possible_tables.contains_key(&key) {
            possible.push(key);
        }
    }
    if let Some((_, new)) = rename {
        if !possible.is_empty() {
            record_rename(state, possible.iter().cloned(), new, provenance);
            if definite_rename && earlier_binding_proven_absent {
                state.possible_tables.remove(&possible[0]);
            }
            return true;
        }
    }
    false
}

fn rename_parts(event: &Kind) -> Option<(&SqlQualifiedName, &str)> {
    match event {
        Kind::AlterTable {
            table,
            mutation: crate::schema_state::SqlSchemaTableMutation::RenameTable { new },
            ..
        }
        | Kind::OpaqueAlter {
            table,
            rename_target: Some(new),
            ..
        } => Some((table, new)),
        _ => None,
    }
}

fn record_rename(
    state: &mut SchemaState,
    candidates: impl IntoIterator<Item = (String, String)>,
    new: &str,
    provenance: &SchemaProvenance,
) {
    for key in candidates {
        let mut parents = state.possible_tables.get(&key).cloned().unwrap_or_default();
        if let Some(relation) = state.relations.get(&key) {
            parents.extend(relation.inherited_from.iter().cloned());
        }
        super::apply_table::invalidate_dropped_name(state, Some(&key.0), new);
        state
            .possible_tables
            .entry((key.0.clone(), new.to_owned()))
            .or_default()
            .extend(parents);
        let name = SqlQualifiedName {
            schema: Some(key.0),
            name: new.to_owned(),
        };
        resolve::apply_scoped_opaque(
            state,
            &name,
            &Cat::ALL,
            "rename destination depends on conditional table presence",
            provenance,
        );
    }
}

pub(super) fn opaque_alter(state: &mut SchemaState, event: &Kind, provenance: &SchemaProvenance) {
    if let Kind::OpaqueAlter {
        table,
        rename_target: Some(new),
        ..
    } = event
    {
        if let Some(key) = resolve::relation_key(state, table) {
            record_rename(state, [key], new, provenance);
        }
    }
    scope::opaque_alter(state, event, provenance);
}

pub(super) fn may_have_untracked_binding(state: &SchemaState, schema: &str, name: &str) -> bool {
    schema == "$user"
        || (schema == "pg_temp"
            && (state.has_unmodeled_temp_tables || state.unmodeled_temp_names.contains(name)))
}
