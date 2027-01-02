use super::calls_verb::{handle_net_http, handle_verb};
use super::env::{eval_receiver, mux_verb, GoHelper, RouterState};
use super::mount::handle_mount;
use super::route_calls::{handle_group_callback, handle_route};
use super::route_chain::{handle_gorilla_methods, try_handle_strip_prefix};
use super::route_emit::handle_chi_method;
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
                recv,
                &args,
                owner.clone(),
                source,
                helpers,
                env,
                depth,
                sink,
                out,
                line,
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
            return handle_route(
                recv, &args, owner, source, helpers, env, depth, sink, out, line,
            );
        }
        if field == "Group"
            && handle_group_callback(
                recv,
                &args,
                owner.clone(),
                source,
                helpers,
                env,
                depth,
                sink,
                out,
                line,
            )
        {
            return;
        }
        if field == "Mount"
            && handle_mount(
                recv, &args, owner, source, helpers, env, depth, sink, out, None, line,
            )
        {
            return;
        }
    }
    let states: Vec<_> = args
        .iter()
        .map(|arg| eval_receiver(*arg, source, env))
        .collect();
    let arg_owners: Vec<_> = args
        .iter()
        .map(|arg| {
            let raw_owner = super::constructors::router_owner(*arg, source, env);
            super::mounted::resolve_owner(raw_owner, sink)
        })
        .collect();
    if !sink.inlining {
        if let Some(idx) = super::link::record_call(func, &states, false, source, env, line, sink) {
            super::mounted::record_mounted_local_calls(idx, &arg_owners, sink);
        }
    }
    inline_helper(
        func,
        &states,
        None,
        &arg_owners,
        source,
        helpers,
        depth,
        sink,
        out,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn inline_helper(
    func: Node<'_>,
    states: &[RouterState],
    owner: Option<String>,
    arg_owners: &[Option<(String, Option<String>)>],
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    if depth >= 4 || func.kind() != "identifier" {
        return;
    }
    let name = &source[func.byte_range()];
    let Some(helper) = helpers.get(name) else {
        return;
    };
    let mut sub_env = helper.bind(states);
    if !sub_env
        .values()
        .any(|s| s.prefix().is_some() || matches!(s, RouterState::Bound(_) | RouterState::Multi(_)))
        || sink
            .caller
            .as_ref()
            .is_some_and(|(r, n)| r.is_none() && n == name)
        || !sink.active.insert((None, name.to_owned()))
    {
        return;
    }
    sink.mounted.insert((None, name.to_owned()));
    let scope = super::mounted_scope::enter_inline_scope(&helper.params, arg_owners, sink);
    let mut nested = Vec::new();
    let prev = std::mem::take(&mut sink.owners);
    let prev_inlining = std::mem::replace(&mut sink.inlining, true);
    let prev_require_alias = std::mem::replace(&mut sink.require_owner_alias, true);
    visit_node(
        helper.body,
        source,
        helpers,
        &mut sub_env,
        depth + 1,
        sink,
        &mut nested,
    );
    super::mounted_scope::exit_inline_scope(scope, sink);
    sink.require_owner_alias = prev_require_alias;
    sink.inlining = prev_inlining;
    sink.restore_owners(prev, owner);
    sink.active.remove(&(None, name.to_owned()));
    out.extend(nested);
}

pub(super) use super::mount::join_if;

pub(super) fn call_args(node: Node<'_>) -> Vec<Node<'_>> {
    node.child_by_field_name("arguments")
        .map(|args| {
            args.named_children(&mut args.walk())
                .filter(|n| n.kind() != "comment")
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn first_param_name(func: Node<'_>, source: &str) -> Option<String> {
    let param = func.child_by_field_name("parameters")?.named_child(0)?;
    source
        .get(param.child_by_field_name("name")?.byte_range())
        .map(str::to_string)
}
