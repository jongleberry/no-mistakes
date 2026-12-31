use super::calls::first_param_name;
use super::env::{eval_receiver, seed_params, string_literal, GoHelper, RouterState};
use super::link::GoLocalGap;
use super::mount_call::resolve_owner;
use super::route_emit::{parse_http_method, push_state_route};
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
    if matches!(parent, RouterState::NotRouter) {
        return;
    }
    let Some(cb) = args.get(1) else {
        return;
    };
    let prefix = args.first().and_then(|a| string_literal(*a, source));
    let child = prefix.filter(|s| s.starts_with('/')).map_or(RouterState::Tainted, |seg| parent.nested(&seg));
    let start = out.len();
    let gap_start = sink.local_gaps.len();
    let tainted_closure = matches!(child, RouterState::Tainted) && cb.kind() == "func_literal";
    dispatch_callback(cb, child, owner, source, helpers, env, depth, sink, out, line);
    if tainted_closure {
        sink.local_gaps.truncate(gap_start);
        let message = format!("Cannot resolve Go route prefix on line {line}. Keeping the unmounted routes.");
        sink.local_gaps.push(GoLocalGap { line, message, routes: out[start..].to_vec() });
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
    if matches!(parent, RouterState::NotRouter) {
        return false;
    }
    let cb = args[0];
    if cb.kind() != "func_literal"
        && (!super::constructors::imports_chi(recv, source) || string_literal(cb, source).is_some())
    {
        return false;
    }
    dispatch_callback(
        &cb, parent, owner, source, helpers, env, depth, sink, out, line,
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
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    if cb.kind() == "func_literal" {
        if depth >= 4 {
            return;
        }
        let mut sub_env = env.clone();
        sub_env.extend(seed_params(*cb, source));
        let alias = first_param_name(*cb, source);
        if let Some(first_param) = alias.clone() {
            sub_env.insert(first_param.clone(), child);
            let target_owner = resolve_owner(owner, &sink.owner_aliases);
            sink.owner_aliases.push((first_param, target_owner));
        }
        if let Some(body) = cb.child_by_field_name("body") {
            visit_node(body, source, helpers, &mut sub_env, depth + 1, sink, out);
        }
        if alias.is_some() {
            sink.owner_aliases.pop();
        }
        return;
    }
    if !sink.inlining {
        super::link::record_call(*cb, std::slice::from_ref(&child), source, env, line, sink);
    }
    if depth >= 4 || cb.kind() != "identifier" {
        return;
    }
    let name = &source[cb.byte_range()];
    let Some(helper) = helpers.get(name) else {
        return;
    };
    let mut sub_env = helper.bind(&[child]);
    if !sub_env.values().any(|s| s.prefix().is_some() || matches!(s, RouterState::Bound(_)))
        || sink.caller.as_ref().is_some_and(|(r, n)| r.is_none() && n == name)
        || !sink.active.insert((None, name.to_owned()))
    {
        return;
    }
    sink.mounted.insert((None, name.to_owned()));
    let mut nested = Vec::new();
    let prev_owners = std::mem::take(&mut sink.owners);
    let prev_inlining = std::mem::replace(&mut sink.inlining, true);
    visit_node(
        helper.body,
        source,
        helpers,
        &mut sub_env,
        depth + 1,
        sink,
        &mut nested,
    );
    sink.inlining = prev_inlining;
    sink.restore_owners(prev_owners, owner);
    sink.active.remove(&(None, name.to_owned()));
    out.extend(nested);
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_chi_method(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    env: &HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) -> bool {
    if !super::constructors::imports_chi(recv, source) || args.len() < 3 {
        return false;
    }
    let state = eval_receiver(recv, source, env);
    if matches!(state, RouterState::NotRouter) {
        return false;
    }
    let (Some(raw), Some(h)) = (
        string_literal(args[1], source).filter(|s| s.starts_with('/')),
        super::mount::handler_name(args[2], source),
    ) else {
        return true;
    };
    let method = parse_http_method(args[0], source).unwrap_or_else(|| {
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!("Cannot resolve Chi HTTP method on line {line}. Matching all methods."),
            routes: Vec::new(),
        });
        "*".to_owned()
    });
    push_state_route(state, method, &raw, h, owner, line, sink, out);
    true
}
