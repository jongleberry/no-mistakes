use super::env::{
    eval_receiver, string_literal, GoHelper, ReturnedKind, RouterCallRef, RouterState,
};
use super::link::GoLocalGap;
use super::mount_call::extract_router_call_ref;
use super::mounted::resolve_owner;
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
    let recv_ok = if prefix_override.is_some() {
        parent.is_net_http_router()
    } else {
        parent.is_router()
            && (recv.kind() != "identifier"
                || env.contains_key(&source[recv.byte_range()])
                || super::constructors::imports_router_framework(recv, source))
    };
    if !recv_ok {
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
        None => RouterState::Tainted(String::new()),
    };
    if sub.kind() == "identifier" {
        let Some(sub_name) = source.get(sub.byte_range()) else {
            return true;
        };
        if let Some(call_ref) = env.get(sub_name).and_then(RouterState::call_ref).cloned() {
            mount_call_ref(
                call_ref,
                child.clone(),
                owner.clone(),
                source,
                helpers,
                depth,
                sink,
                out,
            );
            if sink.mounted_locals.contains_key(sub_name)
                || sink
                    .owners
                    .iter()
                    .any(|(ro, _)| ro.as_deref() == Some(sub_name))
            {
                mount_local(sub_name, child, owner, env, sink, out, line);
            }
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

include!("mount_local.rs");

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
    for branch in child.branches() {
        mount_call_ref_branch(
            &call_ref,
            branch,
            owner.clone(),
            source,
            helpers,
            depth,
            sink,
            out,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn mount_call_ref_branch(
    call_ref: &RouterCallRef,
    child: RouterState,
    owner: Option<String>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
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
