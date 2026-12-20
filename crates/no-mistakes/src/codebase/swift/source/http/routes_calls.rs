use super::routes::{eval_builder, visit_node, BuilderState, SwiftHelper};
pub(super) use super::routes_helpers::join_literal_segments;
use super::routes_helpers::{handler_from_args, join_if, lambda_first_param, swift_http_verb};
use super::{labeled_args, method_from_expr, navigation_parts, trailing_closure};
use crate::codebase::lang_frontends::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn handle(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, SwiftHelper<'_>>,
    env: &HashMap<String, BuilderState>,
    depth: usize,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(callee) = node.named_child(0) else {
        return;
    };
    let args = labeled_args(node, source);
    if callee.kind() == "navigation_expression" {
        let Some((recv, member)) = navigation_parts(callee, source) else {
            return;
        };
        if member == "group" && depth < 4 {
            if let Some(lambda) = trailing_closure(node) {
                handle_group_closure(recv, &args, lambda, source, helpers, env, depth, out);
                return;
            }
        }
        if member == "on" {
            handle_on_route(node, recv, &args, source, env, out);
            return;
        }
        if let Some(method) = swift_http_verb(&member) {
            record_verb_route(node, recv, &args, method, source, env, out);
            return;
        }
    }
    if depth >= 4 || callee.kind() != "simple_identifier" {
        return;
    }
    let name = source.get(callee.byte_range()).unwrap_or("").trim();
    let Some(helper) = helpers.get(name) else {
        return;
    };
    let Some((_, arg)) = args.get(helper.param_index) else {
        return;
    };
    let BuilderState::Prefix(prefix) = eval_builder(*arg, source, env) else {
        return;
    };
    let mut sub_env = HashMap::new();
    sub_env.insert(helper.param_name.clone(), BuilderState::Prefix(prefix));
    helper.mounted.set(true);
    visit_node(helper.body, source, helpers, &mut sub_env, depth + 1, out);
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates Swift route group context"
)]
fn handle_group_closure(
    recv: Node<'_>,
    args: &[(Option<String>, Node<'_>)],
    lambda: Node<'_>,
    source: &str,
    helpers: &HashMap<String, SwiftHelper<'_>>,
    env: &HashMap<String, BuilderState>,
    depth: usize,
    out: &mut Vec<NativeRouteFact>,
) {
    let BuilderState::Prefix(base) = eval_builder(recv, source, env) else {
        return;
    };
    let Some(prefix) = join_literal_segments(args, source) else {
        return;
    };
    let sub_prefix = join_if(&base, &prefix);
    let mut sub_env = HashMap::new();
    if let Some(param) = lambda_first_param(lambda, source) {
        sub_env.insert(param, BuilderState::Prefix(sub_prefix));
    }
    visit_node(lambda, source, helpers, &mut sub_env, depth + 1, out);
}

fn handle_on_route(
    node: Node<'_>,
    recv: Node<'_>,
    args: &[(Option<String>, Node<'_>)],
    source: &str,
    env: &HashMap<String, BuilderState>,
    out: &mut Vec<NativeRouteFact>,
) {
    let BuilderState::Prefix(base) = eval_builder(recv, source, env) else {
        return;
    };
    let Some(method) = args
        .iter()
        .find(|(label, _)| label.as_deref() == Some("method"))
        .or_else(|| args.first().filter(|(label, _)| label.is_none()))
        .and_then(|(_, val)| method_from_expr(*val, source))
    else {
        return;
    };
    let path_args: Vec<_> = args
        .iter()
        .enumerate()
        .filter(|(i, (l, _))| {
            !matches!(l.as_deref(), Some("use" | "method" | "body"))
                && !(*i == 0 && l.is_none() && method_from_expr(args[0].1, source).is_some())
        })
        .map(|(_, pair)| pair.clone())
        .collect();
    push_route(node, &base, &path_args, args, method, source, out);
}

fn record_verb_route(
    node: Node<'_>,
    recv: Node<'_>,
    args: &[(Option<String>, Node<'_>)],
    method: &str,
    source: &str,
    env: &HashMap<String, BuilderState>,
    out: &mut Vec<NativeRouteFact>,
) {
    let BuilderState::Prefix(base) = eval_builder(recv, source, env) else {
        return;
    };
    push_route(node, &base, args, args, method.to_string(), source, out);
}

fn push_route(
    node: Node<'_>,
    base: &str,
    path_args: &[(Option<String>, Node<'_>)],
    handler_args: &[(Option<String>, Node<'_>)],
    method: String,
    source: &str,
    out: &mut Vec<NativeRouteFact>,
) {
    if let (Some(path), Some(handler)) = (
        join_literal_segments(path_args, source),
        handler_from_args(handler_args, source),
    ) {
        let implicit_head = method == "GET";
        out.push(NativeRouteFact {
            method,
            path: join_if(base, &path),
            handler,
            line: node.start_position().row + 1,
            implicit_head,
        });
    }
}
