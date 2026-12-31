use super::calls::call_args;
use super::constructors::{is_net_http_alias, router_owner};
use super::env::{eval_receiver, string_literal, GoHelper, RouterState};
use super::link::GoLocalGap;
use super::mount::{handle_mount, handler_name};
use super::mount_call::unwrap_parens;
use super::route_emit::{parse_http_method, push_state_route};
use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn handle_gorilla_methods(
    recv: Node<'_>,
    args: &[Node<'_>],
    source: &str,
    env: &HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) -> bool {
    let Some(func) = (recv.kind() == "call_expression")
        .then(|| recv.child_by_field_name("function"))
        .flatten()
        .filter(|f| f.kind() == "selector_expression")
    else {
        return false;
    };
    let field = func
        .child_by_field_name("field")
        .and_then(|n| source.get(n.byte_range()))
        .unwrap_or("");
    let (Some(inner_recv), true) = (
        func.child_by_field_name("operand"),
        matches!(field, "HandleFunc" | "Handle"),
    ) else {
        return false;
    };
    let inner_args = call_args(recv);
    let state = eval_receiver(inner_recv, source, env);
    let (Some(raw), Some(h)) = (
        inner_args
            .first()
            .and_then(|a| string_literal(*a, source))
            .filter(|s| s.starts_with('/')),
        inner_args.get(1).and_then(|a| handler_name(*a, source)),
    ) else {
        return false;
    };
    if !state.is_router() {
        return false;
    }
    let owner = router_owner(inner_recv, source, env).map(str::to_owned);
    let methods: Vec<_> = args
        .iter()
        .filter_map(|a| parse_http_method(*a, source))
        .collect();
    if methods.len() < args.len() {
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Gorilla mux HTTP method on line {line}. Matching all methods."
            ),
            routes: Vec::new(),
        });
    }
    if methods.is_empty() || methods.len() < args.len() {
        push_state_route(state, "*".to_owned(), &raw, h, owner, line, sink, out);
    } else {
        for m in methods {
            push_state_route(
                state.clone(),
                m,
                &raw,
                h.clone(),
                owner.clone(),
                line,
                sink,
                out,
            );
        }
    }
    true
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn try_handle_strip_prefix(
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
    let recv_ok = eval_receiver(recv, source, env).is_net_http_router()
        && (recv.kind() != "identifier"
            || env.contains_key(&source[recv.byte_range()])
            || is_net_http_alias(recv, source, &source[recv.byte_range()]));
    if !recv_ok {
        return false;
    }
    let Some(second) = args
        .get(1)
        .and_then(|n| unwrap_parens(*n))
        .filter(|n| n.kind() == "call_expression")
    else {
        return false;
    };
    let Some(func) = second
        .child_by_field_name("function")
        .filter(|f| f.kind() == "selector_expression")
    else {
        return false;
    };
    let (Some(op), Some(field)) = (
        func.child_by_field_name("operand"),
        func.child_by_field_name("field"),
    ) else {
        return false;
    };
    if source.get(field.byte_range()) != Some("StripPrefix")
        || !is_net_http_alias(recv, source, source.get(op.byte_range()).unwrap_or(""))
    {
        return false;
    }
    let strip_args = call_args(second);
    let (Some(strip_arg), Some(inner)) = (strip_args.first(), strip_args.get(1)) else {
        return false;
    };
    let inner_is_submux = if inner.kind() == "call_expression" {
        !is_net_http_call(*inner, source)
    } else if inner.kind() == "identifier" {
        matches!(
            eval_receiver(*inner, source, env).concrete(),
            RouterState::Prefix(_) | RouterState::PartialGroup(_) | RouterState::Returned(..)
        )
    } else {
        false
    };
    if !inner_is_submux {
        return false;
    }
    let effective = match (
        args.first().and_then(|a| string_literal(*a, source)),
        string_literal(*strip_arg, source),
    ) {
        (Some(m), Some(s))
            if m.starts_with('/')
                && s.starts_with('/')
                && m.trim_end_matches('/') == s.trim_end_matches('/') =>
        {
            Some(m.trim_end_matches('/').to_owned())
        }
        _ => None,
    };
    let mount_args = [*args.first().unwrap_or(strip_arg), *inner];
    handle_mount(
        recv,
        &mount_args,
        owner,
        source,
        helpers,
        env,
        depth,
        sink,
        out,
        Some(effective),
        line,
    );
    true
}

fn is_net_http_call(node: Node<'_>, source: &str) -> bool {
    let Some(op) = (node.kind() == "call_expression")
        .then(|| node.child_by_field_name("function"))
        .flatten()
        .filter(|f| f.kind() == "selector_expression")
        .and_then(|f| f.child_by_field_name("operand"))
    else {
        return false;
    };
    is_net_http_alias(node, source, source.get(op.byte_range()).unwrap_or(""))
}
