use super::{resolve, scope, steps};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaEventKind as Kind,
};

mod creation;
pub(super) use creation::{
    bindings, bindings_with_temporary_presence, earlier_untracked_binding, inheritance_parent,
    may_have_untracked_binding, record_create,
};

/// A possible earlier table in the path can divert a later mutation from its known target.
pub(super) fn invalidate_shadowed_target(
    state: &mut SchemaState,
    event: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    if matches!(event, Kind::Auxiliary(aux) if matches!(aux.as_ref(), crate::schema_state::SqlSchemaAuxiliaryEvent::DropView { conditional: false, .. } | crate::schema_state::SqlSchemaAuxiliaryEvent::SetViewSchema { .. }))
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
    let drops_binding = matches!(event, Kind::DropTable { .. }) || definite_rename;
    if let Some((_, new)) = rename {
        record_rename(state, candidates.iter().cloned(), new, provenance);
    }
    let has_retained_target = candidates
        .iter()
        .any(|key| state.relations.contains_key(key));
    if !has_retained_target && rename.is_none() {
        return false;
    }
    let can_clear_first = !earlier_untracked_binding(state, &first.0, name);
    let mut range = candidates.into_iter();
    if can_clear_first && drops_binding {
        let first = range.next().expect("first candidate was present");
        if !state.relations.contains_key(&first) {
            state.possible_tables.remove(&first);
        } else if let Kind::DropTable { cascade, .. } = event {
            super::apply_table::drop_resolved_key(state, first, *cascade, provenance);
        } else {
            // A retained, possibly absent source still needs rename destination tracking.
            invalidate_known_target(state, event, first, true, provenance);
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
            parents.extend(
                relation
                    .inherited_from
                    .iter()
                    .chain(&relation.partition_of)
                    .cloned(),
            );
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
