use super::{auxiliary, SchemaProvenance, SchemaState};
use crate::schema_state::events::SqlSchemaForeignServerChange as Change;
use crate::schema_state::ForeignServerUncertainty::{
    ExistingBinding, PossibleRemoval, TentativeCreation,
};
use std::collections::BTreeSet;

pub(super) fn apply(
    state: &mut SchemaState,
    change: &Change,
    conditional: bool,
    provenance: &SchemaProvenance,
) {
    match change {
        Change::Drop {
            names,
            wrappers,
            cascade,
        } => drop_servers(state, names, *wrappers, *cascade, conditional, provenance),
        Change::Create {
            name,
            wrapper,
            if_not_exists,
        } => {
            if (conditional || *if_not_exists)
                && state.uncertain_foreign_servers.get(name) == Some(&PossibleRemoval)
                && state
                    .foreign_servers
                    .get(name)
                    .is_some_and(|current| current != wrapper)
            {
                // A successful recreation can reuse the name under another wrapper.
                state
                    .possible_foreign_wrappers
                    .entry(name.clone())
                    .or_default()
                    .insert(wrapper.clone());
            }
            if conditional {
                if !state.foreign_servers.contains_key(name) {
                    state
                        .uncertain_foreign_servers
                        .entry(name.clone())
                        .or_insert(TentativeCreation);
                }
            } else if *if_not_exists {
                state
                    .foreign_servers
                    .entry(name.clone())
                    .or_insert_with(|| wrapper.clone());
            } else {
                if state.uncertain_foreign_servers.get(name) == Some(&TentativeCreation) {
                    state.uncertain_foreign_servers.remove(name);
                }
                state.possible_foreign_wrappers.remove(name);
                state.foreign_servers.insert(name.clone(), wrapper.clone());
            }
        }
        Change::Rename {
            old,
            new,
            wrapper: true,
        } => rename_wrapper(state, old, new, conditional),
        Change::Rename {
            old,
            new,
            wrapper: false,
        } => {
            if conditional || state.uncertain_foreign_servers.contains_key(old) {
                state.uncertain_foreign_servers.extend([
                    (old.clone(), ExistingBinding),
                    (new.clone(), ExistingBinding),
                ]);
            }
            if conditional {
                return;
            }
            if let Some(names) = state.possible_foreign_wrappers.remove(old) {
                state.possible_foreign_wrappers.insert(new.clone(), names);
            }
            if let Some(wrapper) = state.foreign_servers.remove(old) {
                state.foreign_servers.insert(new.clone(), wrapper);
            }
            for relation in state.relations.values_mut() {
                if relation.foreign_server.as_ref() == Some(old) {
                    relation.foreign_server = Some(new.clone());
                }
                for replacement in &mut relation.possible_replacements {
                    if replacement.foreign_server.as_ref() == Some(old) {
                        replacement.foreign_server = Some(new.clone());
                    }
                }
            }
        }
    }
}

fn drop_servers(
    state: &mut SchemaState,
    names: &[String],
    wrappers: bool,
    cascade: bool,
    conditional: bool,
    provenance: &SchemaProvenance,
) {
    if wrappers && !cascade {
        return;
    }
    let (servers, possible_servers) = drop_targets(state, names, wrappers);
    if !conditional {
        if wrappers {
            forget_dropped_wrappers(state, names, &possible_servers);
        }
        if cascade {
            state
                .uncertain_foreign_servers
                .retain(|server, uncertainty| {
                    *uncertainty != PossibleRemoval || !servers.contains(server)
                });
        }
        state.foreign_servers.retain(|server, _| {
            !servers.contains(server)
                || cascade && state.uncertain_foreign_servers.contains_key(server)
        });
        state
            .possible_foreign_wrappers
            .retain(|server, _| state.foreign_servers.contains_key(server));
    }
    if cascade {
        cascade_tables(
            state,
            &servers,
            &possible_servers,
            wrappers,
            conditional,
            provenance,
        );
    }
    for server in possible_servers
        .into_iter()
        .chain(servers.into_iter().filter(|_| conditional))
    {
        state
            .uncertain_foreign_servers
            .entry(server)
            .or_insert(PossibleRemoval);
    }
}

fn cascade_tables(
    state: &mut SchemaState,
    servers: &BTreeSet<String>,
    possible_servers: &BTreeSet<String>,
    wrappers: bool,
    conditional: bool,
    provenance: &SchemaProvenance,
) {
    let could_target_uncertain = wrappers
        || servers
            .iter()
            .any(|server| state.uncertain_foreign_servers.get(server) == Some(&ExistingBinding));
    let mut tables = Vec::new();
    let mut possible = Vec::new();
    let reason = "foreign server or wrapper drop has uncertain dependencies";
    for (key, relation) in &mut state.relations {
        if !conditional
            && table_drop::remove_definite_server_replacements(
                relation,
                servers,
                &state.uncertain_foreign_servers,
            )
        {
            tables.push(key.clone());
            continue;
        }
        let Some(server) = &relation.foreign_server else {
            continue;
        };
        let targeted = servers.contains(server);
        if (targeted && conditional)
            || possible_servers.contains(server)
            || (targeted && state.uncertain_foreign_servers.contains_key(server))
            || (could_target_uncertain
                && state.uncertain_foreign_servers.get(server) == Some(&ExistingBinding))
        {
            relation.mark_possible_removal(reason, provenance);
            possible.push(key.clone());
        } else if targeted {
            tables.push(key.clone());
        }
    }
    auxiliary::invalidate_possible_relation_removals(state, &possible, true, reason, provenance);
    table_drop::drop_server_tables(state, tables, provenance);
}

mod table_drop;
pub(super) use table_drop::mark_possible_table_drop;

mod targets;
use targets::{drop_targets, forget_dropped_wrappers, rename_wrapper};
