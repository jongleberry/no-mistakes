use super::calls::first_param_name;
use super::env::{eval_receiver, seed_params, string_literal, GoHelper, RouterState};
use super::link::GoLocalGap;
use super::mount_call::unwrap_parens;
use super::mounted::{combine_rel, record_mounted_local_calls, resolve_owner_rel, OwnerAlias};
use super::walk::{visit_node, WalkSink};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::Node;

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_route(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    let parent = eval_receiver(recv, source, env);
    if !parent.is_router() {
        return;
    }
    let Some(cb) = args.get(1).and_then(|n| unwrap_parens(*n)) else {
        return;
    };
    let seg = args
        .first()
        .and_then(|a| string_literal(*a, source))
        .filter(|s| s.starts_with('/'));
    let child = seg
        .as_deref()
        .map_or_else(|| RouterState::Tainted(String::new()), |s| parent.nested(s));
    let start = out.len();
    let gap_start = sink.local_gaps.len();
    let tainted_closure = child.tainted_suffix().is_some() && cb.kind() == "func_literal";
    dispatch_callback(
        &cb,
        child,
        owner,
        seg.as_deref(),
        source,
        helpers,
        env,
        depth,
        sink,
        out,
        line,
    );
    if tainted_closure {
        sink.local_gaps.truncate(gap_start);
        let message =
            format!("Cannot resolve Go route prefix on line {line}. Keeping the unmounted routes.");
        sink.local_gaps.push(GoLocalGap {
            line,
            message,
            routes: out[start..].to_vec(),
        });
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_group_callback(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) -> bool {
    if args.len() != 1 {
        return false;
    }
    let parent = eval_receiver(recv, source, env);
    if !parent.is_router() {
        return false;
    }
    let cb = unwrap_parens(args[0]).unwrap_or(args[0]);
    if cb.kind() != "func_literal"
        && (!super::constructors::imports_chi(recv, source) || string_literal(cb, source).is_some())
    {
        return false;
    }
    dispatch_callback(
        &cb,
        parent,
        owner,
        Some(""),
        source,
        helpers,
        env,
        depth,
        sink,
        out,
        line,
    );
    true
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn dispatch_callback(
    cb: &Node<'_>,
    child: RouterState,
    owner: Option<String>,
    rel_seg: Option<&str>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    let cb = unwrap_parens(*cb).unwrap_or(*cb);
    let target = resolve_owner_rel(owner.as_deref(), &sink.owner_aliases, sink.inlining)
        .map(|(root, rel)| (root, combine_rel(rel, rel_seg)));
    if cb.kind() == "func_literal" {
        if depth >= 4 {
            return;
        }
        let mut sub_env = env.clone();
        let closure_params = seed_params(cb, source);
        sub_env.extend(closure_params.clone());
        let alias = first_param_name(cb, source);
        let shadowed = super::mounted_scope::shadow_closure_params(
            &closure_params,
            alias.as_deref(),
            target.as_ref().map(|(root, _)| root.as_str()),
            sink,
        );
        let alias_start = sink.owner_aliases.len();
        if let Some(first_param) = alias {
            sub_env.insert(first_param.clone(), child);
            sink.owner_aliases.push(OwnerAlias {
                alias: first_param,
                owner: target.as_ref().map(|(root, _)| root.clone()),
                rel_prefix: target.as_ref().and_then(|(_, rel)| rel.clone()),
            });
        }
        if let Some(body) = cb.child_by_field_name("body") {
            visit_node(body, source, helpers, &mut sub_env, depth + 1, sink, out);
        }
        sink.owner_aliases.truncate(alias_start);
        shadowed.restore(sink);
        for (k, v) in sub_env {
            if !closure_params.contains_key(&k) && env.get(&k) != Some(&v) {
                env.insert(k, v);
            }
        }
        return;
    }
    if cb.kind() == "nil" {
        return;
    }
    if super::link::callee_target(cb, source, env).is_none() {
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Go route callback on line {line}. Mounted route prefixes may be missing."
            ),
            routes: Vec::new(),
        });
        return;
    }
    let (args, arg_owners) = (std::slice::from_ref(&child), [target]);
    if !sink.inlining {
        if let Some(idx) = super::link::record_call(cb, args, true, source, env, line, sink) {
            record_mounted_local_calls(idx, &arg_owners, sink);
        }
    }
    super::calls::inline_helper(
        cb,
        args,
        owner,
        &arg_owners,
        source,
        helpers,
        depth,
        sink,
        out,
    );
}
