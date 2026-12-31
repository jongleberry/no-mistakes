use super::env::RouterState;
use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};

#[derive(Clone, Debug)]
pub(super) struct OwnerAlias {
    pub(super) alias: String,
    pub(super) owner: Option<String>,
    pub(super) rel_prefix: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct MountedLocalCall {
    pub(super) call_idx: usize,
    pub(super) arg_idx: usize,
    pub(super) rel_prefix: String,
}

pub(super) fn resolve_owner_rel(
    owner: Option<&str>,
    aliases: &[OwnerAlias],
    require_alias: bool,
) -> Option<(String, Option<String>)> {
    let name = owner?;
    if let Some(entry) = aliases.iter().rev().find(|e| e.alias == name) {
        return entry
            .owner
            .clone()
            .map(|root| (root, entry.rel_prefix.clone()));
    }
    (!require_alias).then(|| (name.to_owned(), Some(String::new())))
}

pub(super) fn resolve_owner(owner: Option<String>, aliases: &[OwnerAlias]) -> Option<String> {
    resolve_owner_rel(owner.as_deref(), aliases, false).map(|(root, _)| root)
}

pub(super) fn combine_rel(base: Option<String>, seg: Option<&str>) -> Option<String> {
    let (base, seg) = (base?, seg?);
    if base.is_empty() {
        Some(seg.to_owned())
    } else if seg.is_empty() {
        Some(base)
    } else {
        Some(join_route_prefix(&base, seg))
    }
}

pub(super) fn save_mounted_local(
    owner: Option<&str>,
    mut raw: NativeRouteFact,
    sink: &mut WalkSink,
) {
    let Some((root, Some(rel))) = resolve_owner_rel(owner, &sink.owner_aliases, sink.inlining)
    else {
        return;
    };
    let Some(saved) = sink.mounted_locals.get_mut(&root) else {
        return;
    };
    if !rel.is_empty() {
        raw.path = join_route_prefix(&rel, &raw.path);
    }
    saved.push(raw);
}

pub(super) fn record_mounted_local_calls(
    call_idx: usize,
    arg_owners: &[Option<(String, Option<String>)>],
    sink: &mut WalkSink,
) {
    for (arg_idx, owner) in arg_owners.iter().enumerate() {
        let Some((root, Some(rel_prefix))) = owner else {
            continue;
        };
        if sink
            .calls
            .get(call_idx)
            .and_then(|c| c.arguments.get(arg_idx))
            .is_some()
        {
            sink.mounted_local_calls
                .entry(root.clone())
                .or_default()
                .push(MountedLocalCall {
                    call_idx,
                    arg_idx,
                    rel_prefix: rel_prefix.clone(),
                });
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
        let Some(slot) = sink
            .calls
            .get_mut(mc.call_idx)
            .and_then(|c| c.arguments.get_mut(mc.arg_idx))
        else {
            continue;
        };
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

pub(super) fn push_param_aliases(
    params: &std::collections::HashMap<String, RouterState>,
    arg_owners: &[Option<(String, Option<String>)>],
    aliases: &mut Vec<OwnerAlias>,
) -> usize {
    let start = aliases.len();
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
    start
}
