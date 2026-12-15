use super::{named, uncertain};
use crate::schema_state::routine_gaps::OpaqueRoutineScope;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};
use std::collections::BTreeSet;

pub(super) fn apply(
    state: &mut SchemaState,
    target: &SqlSchemaFunctionRef,
    new: &SqlQualifiedName,
    conditional: bool,
    known_path: bool,
    at: &SchemaProvenance,
) {
    let keys = uncertain::routine_targets(state, target, false, known_path);
    let exact = known_path
        && !conditional
        && matches!(keys.as_slice(), [key] if state.functions[key].has_proven_identity());
    if let Some(destination) = &new.schema {
        let resolved = match keys.as_slice() {
            [key] if exact => Some(key.schema.as_str()),
            _ => None,
        };
        inherit_inventory_gaps(
            state,
            target.name.schema.as_ref(),
            resolved,
            known_path,
            destination,
            || {},
        );
    }
    if keys.is_empty() {
        named::invalidate_untracked_function(state, &target.name, false, at);
        return;
    }
    let unproven_definitions: Vec<_> = keys
        .iter()
        .map(|key| !state.functions[key].has_proven_definition())
        .collect();
    named::invalidate_functions(state, keys.clone(), at);
    for (key, unproven) in keys.into_iter().zip(unproven_definitions) {
        let mut destination = key.clone();
        destination.name.clone_from(&new.name);
        if let Some(schema) = &new.schema {
            destination.schema.clone_from(schema);
        }
        if state.functions.contains_key(&destination) {
            continue;
        }
        if unproven {
            for scope in state.opaque_routine_statements.values_mut() {
                scope.propagate_move(&key, &destination);
            }
        }
        let function = if exact {
            state.functions.remove(&key).expect("resolved routine")
        } else {
            state.functions[&key].clone()
        };
        state.functions.insert(destination, function);
    }
}

fn inherit_inventory_gaps(
    state: &mut SchemaState,
    qualified: Option<&String>,
    resolved: Option<&str>,
    known_path: bool,
    destination: &str,
    visit: impl Fn() + Copy,
) {
    if state.last_routine_inventory_drop.is_none() {
        return;
    }
    let sources = possible_sources(state, qualified, resolved, known_path);
    // An unresolved path may include a schema that predates every drop.
    let start = sources
        .as_ref()
        .and_then(|names| {
            names
                .iter()
                .map(|name| state.unscoped_routine_start(name))
                .min()
        })
        .unwrap_or_default();
    let inherited: BTreeSet<_> = if let Some(sources) = sources {
        sources
            .into_iter()
            .flat_map(|schema| inventory_gaps(state, schema, visit))
            .collect()
    } else {
        let imported: BTreeSet<_> = state
            .routine_inventory_imports
            .values()
            .flatten()
            .inspect(|_| visit())
            .copied()
            .collect();
        state
            .opaque_routine_statements
            .iter()
            .filter_map(|(&index, scope)| {
                let OpaqueRoutineScope::InventoryDrop { order, schemas, .. } = scope else {
                    return None;
                };
                visit();
                schemas
                    .as_ref()
                    .is_none_or(|schemas| {
                        schemas.iter().any(|schema| {
                            // Database identity gates final diagnostics only. A move
                            // cannot carry a drop older than its source namespace.
                            state
                                .routine_schema_start
                                .get(schema)
                                .is_none_or(|start| order > start)
                        }) || imported.contains(&index)
                    })
                    .then_some(index)
            })
            .collect()
    };
    state.inherit_routine_start(destination, start);
    if !inherited.is_empty() {
        state
            .routine_inventory_imports
            .entry(destination.into())
            .or_default()
            .extend(inherited);
    }
}

fn inventory_gaps<'a>(
    state: &'a SchemaState,
    schema: &'a str,
    visit: impl Fn() + Copy + 'a,
) -> impl Iterator<Item = usize> + 'a {
    let index = &state.routine_gap_index;
    let start = state
        .routine_schema_start
        .get(schema)
        .copied()
        .unwrap_or_default();
    let recent = move |entries: &'a [(usize, usize)]| {
        let offset = entries.partition_point(|&(order, _)| {
            visit();
            order <= start
        });
        entries[offset..].iter().map(move |&(_, gap)| {
            visit();
            gap
        })
    };
    recent(&index.global)
        .chain(
            index
                .by_schema
                .get(crate::idents::stored_identifier(schema))
                .into_iter()
                .flat_map(move |entries| recent(entries)),
        )
        .chain(
            state
                .routine_inventory_imports
                .get(schema)
                .into_iter()
                .flatten()
                .copied(),
        )
}

fn possible_sources<'a>(
    state: &'a SchemaState,
    qualified: Option<&'a String>,
    resolved: Option<&str>,
    known_path: bool,
) -> Option<Vec<&'a str>> {
    if let Some(schema) = qualified {
        return Some(vec![schema]);
    }
    if !known_path {
        return None;
    }
    let mut sources: Vec<_> = state
        .search_path
        .iter()
        .map(String::as_str)
        .filter(|schema| *schema != "pg_temp")
        .collect();
    if !sources.contains(&"pg_catalog") {
        sources.insert(0, "pg_catalog");
    }
    if let Some(index) = sources.iter().position(|schema| Some(*schema) == resolved) {
        sources.truncate(index + 1);
    }
    (!sources.contains(&"$user")).then_some(sources)
}

#[cfg(test)]
mod tests;
