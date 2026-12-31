use super::env::{
    eval_receiver, string_literal, GoHelper, ReturnedKind, RouterCallRef, RouterState,
};
use super::link::GoLocalGap;
use super::mount_call::extract_router_call_ref;
use super::mounted::{
    combine_rel, record_mounted_local_mount_call, resolve_owner_rel, save_mounted_route_to_root,
};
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
    let prefix = match prefix_override {
        Some(override_val) => override_val,
        None => args.first().and_then(|a| string_literal(*a, source)),
    }
    .filter(|p| p.starts_with('/') || p.is_empty());
    let parent_target = resolve_owner_rel(owner.as_deref(), &sink.owner_aliases, sink.inlining);
    let parent_rel = parent_target
        .as_ref()
        .map(|(root, rel)| (root.clone(), combine_rel(rel.clone(), prefix.as_deref())));
    let owner = parent_target.map(|(root, _)| root);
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
                parent_rel.as_ref(),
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
                mount_local(
                    sub_name,
                    child,
                    owner,
                    parent_rel.as_ref(),
                    env,
                    sink,
                    out,
                    line,
                );
            }
            return true;
        }
        mount_local(
            sub_name,
            child,
            owner,
            parent_rel.as_ref(),
            env,
            sink,
            out,
            line,
        );
        return true;
    }
    if let Some(call_ref) = extract_router_call_ref(*sub, source, env, &sink.var_types) {
        mount_call_ref(
            call_ref,
            child,
            owner,
            parent_rel.as_ref(),
            source,
            helpers,
            depth,
            sink,
            out,
        );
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
include!("mount_ref.rs");

pub(super) use super::mount_call::{handler_name, join_if};
