use super::env::RouterState;
use super::mounted::{
    join_rel, record_call_to_ancestors, save_mounted_route_to_root, MountedLocalCall, OwnerAlias,
};
use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;

struct SavedHistory {
    routes: Option<Vec<NativeRouteFact>>,
    calls: Option<Vec<MountedLocalCall>>,
    parents: Option<Vec<(String, String)>>,
}

fn restore_entry<V>(map: &mut HashMap<String, V>, name: String, value: Option<V>) {
    match value {
        Some(v) => {
            map.insert(name, v);
        }
        None => {
            map.remove(&name);
        }
    }
}

#[derive(Default)]
pub(super) struct ShadowedHistory {
    entries: HashMap<String, SavedHistory>,
}

impl ShadowedHistory {
    pub(super) fn shadow(&mut self, name: &str, sink: &mut WalkSink) {
        if self.entries.contains_key(name) {
            return;
        }
        self.entries.insert(
            name.to_owned(),
            SavedHistory {
                routes: sink.mounted_locals.remove(name),
                calls: sink.mounted_local_calls.remove(name),
                parents: sink.mounted_local_parents.remove(name),
            },
        );
        if sink.owner_aliases.iter().any(|e| e.alias == name) {
            sink.owner_aliases.push(OwnerAlias {
                alias: name.to_owned(),
                owner: Some(name.to_owned()),
                rel_prefix: Some(String::new()),
            });
        }
    }

    pub(super) fn restore(self, sink: &mut WalkSink) {
        for (name, saved) in self.entries {
            restore_entry(&mut sink.mounted_locals, name.clone(), saved.routes);
            restore_entry(&mut sink.mounted_local_calls, name.clone(), saved.calls);
            restore_entry(&mut sink.mounted_local_parents, name, saved.parents);
        }
    }
}

pub(super) fn clear_mount_state(sink: &mut WalkSink) {
    sink.mounted_locals.clear();
    sink.mounted_local_calls.clear();
    sink.mounted_local_parents.clear();
}

pub(super) fn clear_var_history(name: &str, sink: &mut WalkSink) {
    sink.mounted_locals.remove(name);
    sink.mounted_local_calls.remove(name);
    sink.mounted_local_parents.remove(name);
}

pub(super) fn shadow_closure_params(
    closure_params: &HashMap<String, RouterState>,
    alias: Option<&str>,
    target_owner: Option<&str>,
    sink: &mut WalkSink,
) -> ShadowedHistory {
    let mut shadowed = ShadowedHistory::default();
    for param in closure_params.keys() {
        if alias == Some(param.as_str()) && target_owner == Some(param.as_str()) {
            continue;
        }
        shadowed.shadow(param, sink);
    }
    shadowed
}

pub(super) fn enter_inline_scope(
    params: &HashMap<String, RouterState>,
    arg_owners: &[Option<(String, Option<String>)>],
    sink: &mut WalkSink,
) -> (Vec<OwnerAlias>, ShadowedHistory) {
    let prev_aliases = std::mem::take(&mut sink.owner_aliases);
    let mut shadowed = ShadowedHistory::default();
    for (param, state) in params {
        let same_target = state
            .slot()
            .and_then(|i| arg_owners.get(i))
            .and_then(|o| o.as_ref())
            .is_some_and(|(root, _)| root == param);
        if !same_target {
            shadowed.shadow(param, sink);
        }
    }
    push_param_aliases(params, arg_owners, &mut sink.owner_aliases);
    (prev_aliases, shadowed)
}

pub(super) fn exit_inline_scope(
    (prev_aliases, shadowed): (Vec<OwnerAlias>, ShadowedHistory),
    sink: &mut WalkSink,
) {
    sink.owner_aliases = prev_aliases;
    shadowed.restore(sink);
}

pub(super) fn link_mounted_child(
    child_name: &str,
    parent_root: &str,
    parent_prefix: &str,
    raw_routes: &[NativeRouteFact],
    sink: &mut WalkSink,
) {
    if parent_root == child_name || !sink.mounted_locals.contains_key(parent_root) {
        return;
    }
    for raw in raw_routes {
        save_mounted_route_to_root(parent_root, parent_prefix, raw.clone(), sink);
    }
    let parents = sink
        .mounted_local_parents
        .entry(child_name.to_owned())
        .or_default();
    let link = (parent_root.to_owned(), parent_prefix.to_owned());
    if !parents.contains(&link) {
        parents.push(link);
    }
    if let Some(child_calls) = sink.mounted_local_calls.get(child_name).cloned() {
        for mc in child_calls {
            record_call_to_ancestors(
                mc.call_idx,
                mc.arg_idx,
                parent_root,
                &join_rel(parent_prefix, &mc.rel_prefix),
                sink,
            );
        }
    }
}

pub(super) fn replay_mounted_local_calls(
    sub_name: &str,
    child: &RouterState,
    already_mounted: bool,
    sink: &mut WalkSink,
) {
    let Some(calls) = sink.mounted_local_calls.get(sub_name) else {
        return;
    };
    for mc in calls {
        let Some(call) = sink.calls.get_mut(mc.call_idx) else {
            continue;
        };
        let slot = match mc.arg_idx {
            Some(i) => call.arguments.get_mut(i),
            None => call.mount_prefix.as_mut(),
        };
        let Some(slot) = slot else { continue };
        let next = if mc.rel_prefix.is_empty() {
            child.clone()
        } else {
            child.clone().nested(&mc.rel_prefix)
        };
        *slot = if already_mounted {
            slot.clone().combine(next)
        } else {
            next
        };
    }
}

fn push_param_aliases(
    params: &HashMap<String, RouterState>,
    arg_owners: &[Option<(String, Option<String>)>],
    aliases: &mut Vec<OwnerAlias>,
) {
    for (param, state) in params {
        let Some(idx) = state.slot() else { continue };
        let Some(Some((root, rel))) = arg_owners.get(idx) else {
            continue;
        };
        aliases.push(OwnerAlias {
            alias: param.clone(),
            owner: Some(root.clone()),
            rel_prefix: rel.clone(),
        });
    }
}
