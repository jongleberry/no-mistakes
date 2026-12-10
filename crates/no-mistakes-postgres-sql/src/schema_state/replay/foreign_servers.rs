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
        } => {
            drop_servers(state, names, *wrappers, *cascade, conditional, provenance);
            state.foreign_servers_uncertain |= conditional;
        }
        _ if conditional => state.foreign_servers_uncertain = true,
        Change::Create {
            name,
            wrapper,
            if_not_exists,
        } => {
            if *if_not_exists {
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
            for wrapper in state.foreign_servers.values_mut() {
                if wrapper == old {
                    wrapper.clone_from(new);
                }
            }
        }
        Change::Rename {
            old,
            new,
            wrapper: false,
        } => {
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
    if cascade && (conditional || state.foreign_servers_uncertain) {
        for relation in state.relations.values_mut() {
            if relation
                .foreign_server
                .as_ref()
                .is_some_and(|server| state.foreign_servers_uncertain || servers.contains(server))
            {
                relation.mark_unknown(
                    Cat::Partitions,
                    "foreign server or wrapper drop has uncertain dependencies",
                    provenance,
                );
            }
        }
        return;
    }
    if conditional {
        return;
    }
    state
        .foreign_servers
        .retain(|server, _| !servers.contains(server));
    if cascade {
        let tables: Vec<_> = state
            .relations
            .iter()
            .filter_map(|(key, relation)| {
                relation
                    .foreign_server
                    .as_ref()
                    .filter(|server| servers.contains(*server))
                    .map(|_| key.clone())
            })
            .collect();
        for table in tables {
            if state.relations.contains_key(&table) {
                apply_table::drop_resolved_key(state, table, true, provenance);
            }
        }
    }
}
