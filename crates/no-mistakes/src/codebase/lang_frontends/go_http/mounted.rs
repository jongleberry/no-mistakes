use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub(super) struct OwnerAlias {
    pub(super) alias: String,
    pub(super) owner: Option<String>,
    pub(super) rel_prefix: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct MountedLocalCall {
    pub(super) call_idx: usize,
    pub(super) arg_idx: Option<usize>,
    pub(super) rel_prefix: String,
}

pub(super) fn join_rel(base: &str, seg: &str) -> String {
    if base.is_empty() {
        seg.to_owned()
    } else if seg.is_empty() {
        base.to_owned()
    } else {
        join_route_prefix(base, seg)
    }
}

pub(super) fn resolve_owner(
    owner: Option<&str>,
    sink: &WalkSink,
) -> Option<(String, Option<String>)> {
    let name = owner?;
    if let Some(entry) = sink.owner_aliases.iter().rev().find(|e| e.alias == name) {
        return entry
            .owner
            .clone()
            .map(|root| (root, entry.rel_prefix.clone()));
    }
    (!sink.require_owner_alias).then(|| (name.to_owned(), Some(String::new())))
}

pub(super) fn combine_rel(base: Option<String>, seg: Option<&str>) -> Option<String> {
    Some(join_rel(&base?, seg?))
}

pub(super) fn clear_var_history(name: &str, sink: &mut WalkSink) {
    sink.mounted_locals.remove(name);
    sink.mounted_local_calls.remove(name);
    sink.mounted_local_parents.remove(name);
    for parents in sink.mounted_local_parents.values_mut() {
        parents.retain(|(parent, _)| parent != name);
    }
}

fn visit_ancestors(
    target: &str,
    prefix: &str,
    sink: &mut WalkSink,
    ancestors: &mut Vec<String>,
    seen: &mut HashSet<(String, String)>,
    visit: &mut impl FnMut(&mut WalkSink, &str, &str),
) {
    if ancestors.iter().any(|a| a == target) || !seen.insert((target.to_owned(), prefix.to_owned()))
    {
        return;
    }
    visit(sink, target, prefix);
    let Some(parents) = sink.mounted_local_parents.get(target).cloned() else {
        return;
    };
    ancestors.push(target.to_owned());
    for (parent, parent_prefix) in parents {
        visit_ancestors(
            &parent,
            &join_rel(&parent_prefix, prefix),
            sink,
            ancestors,
            seen,
            visit,
        );
    }
    ancestors.pop();
}

pub(super) fn save_mounted_route_to_root(
    root: &str,
    rel: &str,
    raw: NativeRouteFact,
    sink: &mut WalkSink,
) {
    let mut ancestors = Vec::new();
    let mut seen = HashSet::new();
    visit_ancestors(
        root,
        rel,
        sink,
        &mut ancestors,
        &mut seen,
        &mut |sink, target, prefix| {
            if let Some(saved) = sink.mounted_locals.get_mut(target) {
                let mut fact = raw.clone();
                if !prefix.is_empty() {
                    fact.path = join_route_prefix(prefix, &fact.path);
                }
                saved.push(fact);
            }
        },
    );
}

pub(super) fn save_mounted_local(owner: Option<&str>, raw: NativeRouteFact, sink: &mut WalkSink) {
    let Some((root, Some(rel))) = resolve_owner(owner, sink) else {
        return;
    };
    save_mounted_route_to_root(&root, &rel, raw, sink);
}

pub(super) fn record_call_to_ancestors(
    call_idx: usize,
    arg_idx: Option<usize>,
    root: &str,
    rel: &str,
    sink: &mut WalkSink,
) {
    let mut ancestors = Vec::new();
    let mut seen = HashSet::new();
    visit_ancestors(
        root,
        rel,
        sink,
        &mut ancestors,
        &mut seen,
        &mut |sink, target, prefix| {
            sink.mounted_local_calls
                .entry(target.to_owned())
                .or_default()
                .push(MountedLocalCall {
                    call_idx,
                    arg_idx,
                    rel_prefix: prefix.to_owned(),
                });
        },
    );
}

pub(super) fn record_mounted_local_mount_call(
    call_idx: usize,
    root: &str,
    rel_prefix: &str,
    sink: &mut WalkSink,
) {
    record_call_to_ancestors(call_idx, None, root, rel_prefix, sink);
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
            record_call_to_ancestors(call_idx, Some(arg_idx), root, rel_prefix, sink);
        }
    }
}
