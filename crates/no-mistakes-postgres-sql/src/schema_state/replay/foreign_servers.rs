use super::{apply_table, auxiliary, SchemaProvenance, SchemaState};
use crate::schema_state::events::SqlSchemaForeignServerChange as Change;
use crate::schema_state::ForeignServerUncertainty::{ExistingBinding, TentativeCreation};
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
    state.uncertain_foreign_servers.extend(
        possible_servers
            .into_iter()
            .chain(servers.into_iter().filter(|_| conditional))
            .map(|server| (server, ExistingBinding)),
    );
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
            .any(|server| state.uncertain_foreign_servers.contains_key(server));
    let mut tables = Vec::new();
    let mut possible = Vec::new();
    let reason = "foreign server or wrapper drop has uncertain dependencies";
    for (key, relation) in &mut state.relations {
        let Some(server) = &relation.foreign_server else {
            continue;
        };
        let targeted = servers.contains(server);
        if (targeted && conditional)
            || possible_servers.contains(server)
            || (could_target_uncertain && state.uncertain_foreign_servers.contains_key(server))
        {
            relation
                .coverage
                .mark_possible_partition_removal(reason, provenance);
            possible.push(key.clone());
        } else if targeted {
            tables.push(key.clone());
        }
    }
    auxiliary::invalidate_possible_relation_removals(state, &possible, true, reason, provenance);
    for table in tables {
        if state.relations.contains_key(&table) {
            apply_table::drop_resolved_key(state, table, true, provenance);
        }
    }
}

mod table_drop;
pub(super) use table_drop::mark_possible_table_drop;

mod targets;
use targets::{drop_targets, rename_wrapper};
