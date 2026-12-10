use super::{apply_table, SchemaProvenance, SchemaState};
use crate::schema_state::events::SqlSchemaForeignServerChange as Change;
use crate::schema_state::SchemaCoverageCategory as Cat;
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
                state.uncertain_foreign_servers.insert(name.clone());
            } else if *if_not_exists {
                state
                    .foreign_servers
                    .entry(name.clone())
                    .or_insert_with(|| wrapper.clone());
            } else {
                state.foreign_servers.insert(name.clone(), wrapper.clone());
            }
        }
        Change::Rename {
            old,
            new,
            wrapper: true,
        } => {
            for (server, wrapper) in &mut state.foreign_servers {
                if wrapper == old {
                    if conditional {
                        state.uncertain_foreign_servers.insert(server.clone());
                    } else {
                        wrapper.clone_from(new);
                    }
                }
            }
        }
        Change::Rename {
            old,
            new,
            wrapper: false,
        } => {
            if conditional || state.uncertain_foreign_servers.contains(old) {
                state
                    .uncertain_foreign_servers
                    .extend([old.clone(), new.clone()]);
            }
            if conditional {
                return;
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
    let servers: BTreeSet<_> = if wrappers {
        state
            .foreign_servers
            .iter()
            .filter_map(|(server, wrapper)| names.contains(wrapper).then_some(server.clone()))
            .collect()
    } else {
        names.iter().cloned().collect()
    };
    if !conditional {
        state.foreign_servers.retain(|server, _| {
            !servers.contains(server) || cascade && state.uncertain_foreign_servers.contains(server)
        });
    }
    if cascade {
        cascade_tables(state, &servers, wrappers, conditional, provenance);
    }
    if conditional {
        state.uncertain_foreign_servers.extend(servers);
    }
}

fn cascade_tables(
    state: &mut SchemaState,
    servers: &BTreeSet<String>,
    wrappers: bool,
    conditional: bool,
    provenance: &SchemaProvenance,
) {
    let could_target_uncertain = wrappers || !servers.is_disjoint(&state.uncertain_foreign_servers);
    let mut tables = Vec::new();
    for (key, relation) in &mut state.relations {
        let Some(server) = &relation.foreign_server else {
            continue;
        };
        let targeted = servers.contains(server);
        if (targeted && conditional)
            || (could_target_uncertain && state.uncertain_foreign_servers.contains(server))
        {
            relation.mark_unknown(
                Cat::Partitions,
                "foreign server or wrapper drop has uncertain dependencies",
                provenance,
            );
        } else if targeted {
            tables.push(key.clone());
        }
    }
    for table in tables {
        if state.relations.contains_key(&table) {
            apply_table::drop_resolved_key(state, table, true, provenance);
        }
    }
}
