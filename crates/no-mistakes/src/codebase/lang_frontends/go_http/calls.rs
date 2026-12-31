use super::env::{
    eval_receiver, mux_verb, parse_go_pattern, string_literal, GoHelper, RouterState,
};
use super::link::GoLocalGap;
use super::mount::{handle_mount, handler_name};
use super::route_calls::{handle_chi_method, handle_group_callback, handle_route};
use super::route_chain::{handle_gorilla_methods, try_handle_strip_prefix};
use super::walk::{visit_node, WalkSink};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn handle_call(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let line = node.start_position().row + 1;
    let args = call_args(node);
    if func.kind() == "selector_expression" {
        let field = func
            .child_by_field_name("field")
            .and_then(|n| source.get(n.byte_range()))
            .unwrap_or("");
        let Some(recv) = func.child_by_field_name("operand") else {
            return;
        };
        let owner = super::constructors::router_owner(recv, source, env).map(str::to_owned);
        if matches!(field, "HandleFunc" | "Handle") {
            if try_handle_strip_prefix(
                recv, &args, owner.clone(), source, helpers, env, depth, sink, out, line,
            ) {
                return;
            }
            handle_net_http(recv, &args, owner, source, env, line, sink, out);
            return;
        }
        if field == "Methods" && handle_gorilla_methods(recv, &args, source, env, sink, out, line) {
            return;
        }
        if matches!(field, "Method" | "MethodFunc")
            && handle_chi_method(recv, &args, owner.clone(), source, env, sink, out, line)
        {
            return;
        }
        if let Some(method) = mux_verb(field) {
            return handle_verb(recv, &args, method, owner, source, env, line, sink, out);
        }
        if field == "Route" {
            return handle_route(recv, &args, owner, source, helpers, env, depth, sink, out, line);
        }
        if field == "Group"
            && handle_group_callback(recv, &args, owner.clone(), source, helpers, env, depth, sink, out, line)
        {
            return;
        }
        if field == "Mount" {
            return handle_mount(recv, &args, owner, source, helpers, env, depth, sink, out, None, line);
        }
    }
    let states: Vec<_> = args.iter().map(|arg| eval_receiver(*arg, source, env)).collect();
    if !sink.inlining {
        super::link::record_call(func, &states, source, env, line, sink);
    }
    if depth >= 4 || func.kind() != "identifier" {
        return;
    }
    let name = &source[func.byte_range()];
    let Some(helper) = helpers.get(name) else {
        return;
    };
    let mut sub_env = helper.bind(&states);
    if !sub_env
        .values()
        .any(|s| s.prefix().is_some() || matches!(s, RouterState::Bound(_)))
        || sink.caller.as_ref().is_some_and(|(r, n)| r.is_none() && n == name)
        || !sink.active.insert((None, name.to_owned()))
    {
        return;
    }
    sink.mounted.insert((None, name.to_owned()));
    let mut nested = Vec::new();
    let prev = std::mem::take(&mut sink.owners);
    let prev_inlining = std::mem::replace(&mut sink.inlining, true);
    visit_node(helper.body, source, helpers, &mut sub_env, depth + 1, sink, &mut nested);
    sink.inlining = prev_inlining;
    sink.restore_owners(prev, None);
    sink.active.remove(&(None, name.to_owned()));
    out.extend(nested);
}

#[expect(clippy::too_many_arguments, reason = "Propagates shared Go route walker state")]
fn handle_net_http(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    // A receiver's struct may be declared in another file. Preserve the
    // net/http registration shape unless a local field type contradicts it.
    let receiver = if recv.kind() == "selector_expression" && !env.contains_key(&source[recv.byte_range()]) {
        RouterState::Prefix(String::new())
    } else {
        eval_receiver(recv, source, env)
    };
    let (Some(raw), Some(h)) = (
        args.first().and_then(|a| string_literal(*a, source)),
        args.get(1).and_then(|a| handler_name(*a, source)),
    ) else {
        return;
    };
    let Some((method, pat)) = parse_go_pattern(&raw) else { return };
    let implicit_head = method == "GET";
    if matches!(receiver, RouterState::Tainted) {
        let route = NativeRouteFact { method, path: join_if("", &pat), handler: h, line, implicit_head };
        let message = format!("Cannot resolve Go router prefix on line {line}. Keeping the unmounted route.");
        sink.local_gaps.push(GoLocalGap { line, message, routes: vec![route.clone()] });
        out.push(route);
        return sink.owners.push((owner, None));
    }
    if let Some(base) = receiver.prefix().filter(|_| matches!(receiver.concrete(), RouterState::Prefix(_))) {
        out.push(NativeRouteFact { method, path: join_if(base, &pat), handler: h, line, implicit_head });
        sink.owners.push((owner, receiver.slot()));
    }
}

#[expect(clippy::too_many_arguments, reason = "Propagates shared Go route walker state")]
fn handle_verb(
    recv: Node<'_>,
    args: &[Node<'_>],
    method: &str,
    owner: Option<String>,
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let (state, Some(raw), Some(h)) = (
        eval_receiver(recv, source, env),
        args.first().and_then(|a| string_literal(*a, source)),
        args.get(1).and_then(|a| handler_name(*a, source)),
    ) else {
        return;
    };
    if matches!(state, RouterState::Tainted) {
        let routes = if raw.starts_with('/') {
            let route = NativeRouteFact { method: method.to_string(), path: join_if("", &raw), handler: h, line, implicit_head: false };
            out.push(route.clone());
            sink.owners.push((owner, None));
            vec![route]
        } else {
            Vec::new()
        };
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!("Cannot resolve Go router prefix on line {line}. Keeping the unmounted route."),
            routes,
        });
        return;
    }
    let Some(base) = state.prefix() else { return };
    let pending = raw.is_empty() && state.pending_root();
    let known = matches!(state.concrete(), RouterState::Prefix(p) if !p.is_empty());
    if raw.starts_with('/') || pending || (known && raw.is_empty()) {
        let route = NativeRouteFact { method: method.to_string(), path: join_if(base, &raw), handler: h, line, implicit_head: false };
        if pending { sink.pending_roots.insert(route.clone()); }
        out.push(route);
        sink.owners.push((owner, state.slot()));
        if matches!(state, RouterState::UnknownParameter) { sink.gaps.push(line); }
    }
}

pub(super) use super::mount::join_if;

pub(super) fn call_args(node: Node<'_>) -> Vec<Node<'_>> {
    node.child_by_field_name("arguments")
        .map(|args| args.named_children(&mut args.walk()).filter(|n| n.kind() != "comment").collect())
        .unwrap_or_default()
}

pub(super) fn first_param_name(func: Node<'_>, source: &str) -> Option<String> {
    let param = func.child_by_field_name("parameters")?.named_child(0)?;
    source.get(param.child_by_field_name("name")?.byte_range()).map(str::to_string)
}
