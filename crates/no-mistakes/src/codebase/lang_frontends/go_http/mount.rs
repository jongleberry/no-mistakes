use super::env::{eval_receiver, string_literal, GoHelper, RouterCallRef, RouterState};
use super::link::GoLocalGap;
use super::mount_call::{extract_router_call_ref, resolve_owner};
use super::walk::{visit_node, WalkSink};
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::HashMap;
use tree_sitter::Node;

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_mount(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    prefix_override: Option<Option<String>>,
    line: usize,
) -> bool {
    let parent = eval_receiver(recv, source, env);
    if !parent.is_router()
        || (prefix_override.is_none()
            && recv.kind() == "identifier"
            && !env.contains_key(&source[recv.byte_range()]))
    {
        return false;
    }
    let Some(sub) = args.get(1) else {
        return true;
    };
    let owner = resolve_owner(owner, &sink.owner_aliases);
    let prefix = match prefix_override {
        Some(override_val) => override_val,
        None => args.first().and_then(|a| string_literal(*a, source)),
    }
    .filter(|p| p.starts_with('/') || p.is_empty());
    let child = match prefix {
        Some(seg) => parent.nested(&seg),
        None => RouterState::Tainted,
    };
    if sub.kind() == "identifier" {
        let Some(sub_name) = source.get(sub.byte_range()) else {
            return true;
        };
        if let Some(RouterState::Returned(call_ref)) = env.get(sub_name).cloned() {
            mount_call_ref(call_ref, child, owner, source, helpers, depth, sink, out);
            return true;
        }
        mount_local(sub_name, child, owner, env, sink, out, line);
        return true;
    }
    if let Some(call_ref) = extract_router_call_ref(*sub, source, env, &sink.var_types) {
        mount_call_ref(call_ref, child, owner, source, helpers, depth, sink, out);
        return true;
    }
    sink.local_gaps.push(GoLocalGap {
        line,
        message: format!(
            "Cannot resolve Go mount target on line {line}. Mounted route prefixes may be missing."
        ),
        routes: Vec::new(),
    });
    true
}

fn mount_local(
    sub_name: &str,
    child: RouterState,
    owner: Option<String>,
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    let Some(full_prefix) = child.prefix() else {
        let routes = sink
            .mounted_locals
            .get(sub_name)
            .cloned()
            .unwrap_or_else(|| {
                out.iter()
                    .zip(sink.owners.iter())
                    .filter(|(_, (ro, _))| ro.as_deref() == Some(sub_name))
                    .map(|(r, _)| r.clone())
                    .collect()
            });
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Go mount prefix on line {line}. Keeping the unmounted routes."
            ),
            routes,
        });
        return;
    };
    if let Some(saved) = sink.mounted_locals.get(sub_name).cloned() {
        for raw in saved {
            out.push(NativeRouteFact {
                path: join_route_prefix(full_prefix, &raw.path),
                ..raw
            });
            sink.owners.push((owner.clone(), child.slot()));
        }
        env.insert(sub_name.to_owned(), child);
        return;
    }
    let mut originals = Vec::new();
    for (route, (route_owner, slot)) in out.iter_mut().zip(sink.owners.iter_mut()) {
        if route_owner.as_deref() == Some(sub_name) {
            originals.push(route.clone());
            route.path = join_route_prefix(full_prefix, &route.path);
            *route_owner = owner.clone();
            *slot = child.slot();
        }
    }
    if !originals.is_empty() {
        sink.mounted_locals.insert(sub_name.to_owned(), originals);
        env.insert(sub_name.to_owned(), child);
        return;
    }
    match env.get(sub_name) {
        Some(RouterState::Prefix(_) | RouterState::PartialGroup(_)) => {
            env.insert(sub_name.to_owned(), child);
        }
        _ => sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Go mount target `{sub_name}` on line {line}. Mounted route prefixes may be missing."
            ),
            routes: Vec::new(),
        }),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn mount_call_ref(
    call_ref: RouterCallRef,
    child: RouterState,
    owner: Option<String>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    if !sink.inlining {
        super::link::record_mount_call(&call_ref, child.clone(), sink);
    }
    let Some(full_prefix) = child.prefix() else {
        return;
    };
    if call_ref.pkg.is_some() || call_ref.receiver_type.is_some() || depth >= 4 {
        return;
    }
    let Some(helper) = helpers
        .get(&call_ref.name)
        .filter(|h| h.returns_router && !h.unknown_return)
    else {
        return;
    };
    let key = (None, call_ref.name.clone());
    if sink.caller.as_ref() == Some(&key) || !sink.active.insert(key.clone()) {
        return;
    }
    sink.mounted.insert(key.clone());
    let (mut sub_out, mut sub_env) = (Vec::new(), HashMap::new());
    let prev = std::mem::take(&mut sink.owners);
    let prev_inlining = std::mem::replace(&mut sink.inlining, true);
    visit_node(
        helper.body,
        source,
        helpers,
        &mut sub_env,
        depth + 1,
        sink,
        &mut sub_out,
    );
    sink.inlining = prev_inlining;
    sink.owners = prev;
    sink.active.remove(&key);
    for mut r in sub_out {
        r.path = join_route_prefix(full_prefix, &r.path);
        out.push(r);
        sink.owners.push((owner.clone(), child.slot()));
    }
}

pub(super) use super::mount_call::{handler_name, join_if};
