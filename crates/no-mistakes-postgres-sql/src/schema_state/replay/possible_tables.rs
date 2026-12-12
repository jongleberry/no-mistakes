use super::{resolve, scope, steps};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaEventKind as Kind,
};

mod creation;
mod rename;
pub(super) use creation::{
    bindings, bindings_with_temporary_presence, earlier_untracked_binding, inheritance_parent,
    may_have_untracked_binding, record_create, replacement_parent_bindings,
};
use rename::{record_rename, rename_parts};

/// A possible earlier table in the path can divert a later mutation from its known target.
pub(super) fn invalidate_shadowed_target(
    state: &mut SchemaState,
    event: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    use crate::schema_state::SqlSchemaAuxiliaryEvent as Aux;
    if matches!(event, Kind::Auxiliary(aux) if matches!(aux.as_ref(),
        Aux::DropView { conditional: false, .. } | Aux::RenameView { .. } | Aux::SetViewSchema { .. }))
    {
        return false;
    }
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
                        state.possible_creation_kinds.remove(&key);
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
    let candidates = bindings(
        state,
        &SqlQualifiedName {
            schema: None,
            name: name.to_owned(),
        },
    );
    let Some(first) = candidates.first() else {
        return false;
    };
    if state.relations.contains_key(first) && !state.possibly_removed_tables.contains(first) {
        return false;
    }
    let can_clear_first = !earlier_untracked_binding(state, &first.0, name);
    if definite_rename
        && candidates.len() == 1
        && can_clear_first
        && state
            .relations
            .get(first)
            .is_some_and(|relation| relation.replacement_only)
        && rename.is_some_and(|(_, new)| {
            !resolve::schema_name_taken(state, &first.0, new)
                && !super::names::possibly_occupied(state, &first.0, new)
        })
    {
        // Move the sole modeled source, including its possible absence, to the new name.
        return false;
    }
    let drops_binding = matches!(
        event,
        Kind::DropTable {
            conditional: false,
            ..
        }
    ) || definite_rename;
    if let Some((_, new)) = rename {
        record_rename(state, candidates.iter().cloned(), new, provenance);
    }
    let has_retained_target = candidates
        .iter()
        .any(|key| state.relations.contains_key(key));
    if !has_retained_target && rename.is_none() {
        return false;
    }
    let mut range = candidates.into_iter();
    if can_clear_first && drops_binding {
        let first = range.next().expect("first candidate was present");
        match (event, state.relations.contains_key(&first)) {
            (Kind::DropTable { cascade, .. }, true) => {
                super::apply_table::drop_resolved_key(state, first, *cascade, provenance);
            }
            (Kind::DropTable { .. }, false) => {
                super::apply_table::retire_absent_table(state, first, provenance);
            }
            (_, false) => {
                state.possible_tables.remove(&first);
                state.possible_creation_kinds.remove(&first);
            }
            (_, true) => invalidate_known_target(state, event, first, true, provenance),
        }
    }
    for key in range {
        if state.relations.contains_key(&key) {
            invalidate_known_target(state, event, key, drops_binding, provenance);
        }
    }
    scope::mark_opaque_partition(state, event, provenance);
    true
}

fn invalidate_known_target(
    state: &mut SchemaState,
    event: &Kind,
    key: (String, String),
    drops_binding: bool,
    provenance: &SchemaProvenance,
) {
    let target = SqlQualifiedName {
        schema: Some(key.0.clone()),
        name: key.1.clone(),
    };
    let reason = "statement target may be shadowed by a conditionally created table";
    if let Kind::DropTable { cascade, .. } = event {
        super::apply_table::mark_possible_drop(state, key.clone(), *cascade, reason, provenance);
    } else if drops_binding {
        state.possibly_removed_tables.insert(key.clone());
    }
    if let Kind::AlterTable {
        mutation: crate::schema_state::SqlSchemaTableMutation::NoInherit { parent },
        ..
    } = event
    {
        scope::allow_detached_replacement(state, &key, parent);
    }
    let categories = steps::affected_categories(event);
    if let Kind::CreateIndex(index) = event {
        scope::mark_index_change(state, &target, index.only, reason, provenance);
    } else {
        let only = matches!(
            event,
            Kind::OpaqueAlter { only: true, .. } | Kind::AlterTable { only: true, .. }
        );
        scope::mark_table_change(state, &target, only, &categories, reason, provenance);
    }
    if matches!(
        event,
        Kind::OpaqueAlter {
            invalidate_incoming_foreign_keys: true,
            ..
        }
    ) || matches!(event, Kind::AlterTable { mutation, .. } if mutation.may_change_incoming_foreign_keys())
    {
        scope::invalidate_incoming_keys(
            state,
            vec![key],
            rename_parts(event).is_none(),
            reason,
            provenance,
        );
    }
}

pub(super) fn opaque_alter(state: &mut SchemaState, event: &Kind, provenance: &SchemaProvenance) {
    if let Kind::OpaqueAlter {
        table,
        if_exists,
        rename_target: Some(new),
        ..
    } = event
    {
        let key = resolve::relation_key(state, table);
        super::apply_table::handle_opaque_rename(state, table, key.as_ref(), *if_exists, new);
        if let Some(key) = key {
            let destination = (key.0.clone(), new.clone());
            if scope::partition_rename::retain_candidates(state, &key, destination, provenance) {
                return;
            }
            record_rename(state, [key], new, provenance);
        }
    }
    scope::opaque_alter(state, event, provenance);
}
