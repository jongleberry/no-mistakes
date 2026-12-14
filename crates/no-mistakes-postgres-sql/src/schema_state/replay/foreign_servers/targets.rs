use super::{BTreeSet, SchemaState};

pub(super) fn resolve_drop_targets(
    state: &mut SchemaState,
    names: &[String],
    wrappers: bool,
    conditional: bool,
) -> (BTreeSet<String>, BTreeSet<String>) {
    if !wrappers {
        return (names.iter().cloned().collect(), BTreeSet::new());
    }
    let dropped: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let (servers, possible_servers) = drop_targets(state, &dropped);
    if !conditional {
        forget_dropped_wrappers(state, &dropped, &possible_servers);
    }
    (servers, possible_servers)
}

fn drop_targets(
    state: &SchemaState,
    dropped: &BTreeSet<&str>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut servers = BTreeSet::new();
    let mut possible = BTreeSet::new();
    for (server, wrapper) in &state.foreign_servers {
        let selected = dropped.contains(wrapper.as_str());
        let mut alternatives = state
            .possible_foreign_wrappers
            .get(server)
            .into_iter()
            .flatten();
        if selected
            && alternatives
                .clone()
                .all(|name| dropped.contains(name.as_str()))
        {
            servers.insert(server.clone());
        } else if selected || alternatives.any(|name| dropped.contains(name.as_str())) {
            possible.insert(server.clone());
        }
    }
    (servers, possible)
}

fn forget_dropped_wrappers(
    state: &mut SchemaState,
    dropped: &BTreeSet<&str>,
    possible_servers: &BTreeSet<String>,
) {
    for server in possible_servers {
        let wrapper = state
            .foreign_servers
            .get_mut(server)
            .expect("possible server");
        let alternatives = state
            .possible_foreign_wrappers
            .get_mut(server)
            .expect("partially targeted server has alternative wrappers");
        alternatives.retain(|name| !dropped.contains(name.as_str()));
        if dropped.contains(wrapper.as_str()) {
            *wrapper = alternatives
                .pop_first()
                .expect("a possible binding survives");
        }
    }
}

pub(super) fn rename_wrapper(state: &mut SchemaState, old: &str, new: &str, conditional: bool) {
    for (server, wrapper) in &mut state.foreign_servers {
        let alternatives = state.possible_foreign_wrappers.get_mut(server);
        let matches_primary = wrapper == old;
        if conditional {
            if matches_primary || alternatives.is_some_and(|names| names.contains(old)) {
                state
                    .possible_foreign_wrappers
                    .entry(server.clone())
                    .or_default()
                    .insert(new.to_owned());
            }
        } else {
            if matches_primary {
                new.clone_into(wrapper);
            }
            if let Some(names) = alternatives {
                if names.remove(old) {
                    names.insert(new.to_owned());
                }
                names.remove(wrapper);
            }
        }
    }
}
