use super::anchors::is_temp_path;
use super::bindings::{collect_local_bindings, declarator_name_and_expr, node_params, param_names};
use super::eval::{eval_arg_literals, eval_path_template};
use super::syntax::{
    call_arg_nodes, collect_method_calls, inline_data_rows, is_sink_call, parse_delegate,
    return_expression, split_call_target,
};
use super::{
    clean_ident, CSharpFileReadFacts, CSharpPathHelper, CSharpPathHelperCall, HelperDelegate,
    PathTemplate,
};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) fn summarize_method(
    owner: Option<&str>,
    method: Node<'_>,
    source: &str,
) -> Option<CSharpPathHelper> {
    let name = clean_ident(method.child_by_field_name("name")?, source);
    let bindings = collect_local_bindings(method, source, node_params(method, source));
    let local_delegates = collect_local_delegates(method, source, &bindings);
    let mut is_reader = false;
    let mut template = None;
    let mut delegate = None;
    let mut calls = Vec::new();
    collect_method_calls(method, &mut calls);
    let target_expr = if let Some(sink) = calls.iter().copied().find(|n| is_sink_call(*n, source)) {
        is_reader = true;
        call_arg_nodes(sink).first().copied()
    } else {
        return_expression(method)
    };
    if let Some(expr) = target_expr.filter(|e| !is_temp_path(*e, source)) {
        template = eval_path_template(expr, source, &bindings);
        if template.is_none() {
            delegate = parse_delegate(expr, source, &bindings).or_else(|| {
                (expr.kind() == "identifier")
                    .then(|| local_delegates.get(&clean_ident(expr, source)).cloned())
                    .flatten()
            });
        }
    }
    if !is_reader && template.is_none() && delegate.is_none() {
        return None;
    }
    Some(CSharpPathHelper {
        owner: owner.map(str::to_owned),
        name,
        is_reader,
        template,
        delegate,
    })
}

pub(super) fn collect_method_reads(
    _owner: Option<&str>,
    method: Node<'_>,
    source: &str,
    facts: &mut CSharpFileReadFacts,
) {
    let rows = inline_data_rows(method, source);
    let binding_sets: Vec<BTreeMap<String, PathTemplate>> = if rows.is_empty() {
        vec![collect_local_bindings(
            method,
            source,
            node_params(method, source),
        )]
    } else {
        let params = param_names(method, source);
        rows.into_iter()
            .map(|row| {
                // Bind each data row's concrete parameter values before
                // collecting locals so derived paths evaluate against the row.
                let mut seed = node_params(method, source);
                for (name, value) in params.iter().zip(row) {
                    seed.insert(name.clone(), PathTemplate::from_literals(vec![value]));
                }
                collect_local_bindings(method, source, seed)
            })
            .collect()
    };
    let mut nodes = Vec::new();
    collect_method_calls(method, &mut nodes);
    for bindings in &binding_sets {
        let local_calls = collect_locals(method, source, bindings, |expr| {
            (expr.kind() == "invocation_expression")
                .then(|| build_helper_call(expr, source, bindings, true))
                .flatten()
        });
        for &node in &nodes {
            if is_sink_call(node, source) {
                if let Some(arg) = call_arg_nodes(node).first().copied() {
                    record_sink_arg(arg, source, bindings, &local_calls, facts);
                }
            } else if node.kind() == "invocation_expression" {
                if let Some(call) = build_helper_call(node, source, bindings, false) {
                    facts.helper_calls.push(call);
                }
            }
        }
    }
}

fn collect_locals<T: Clone>(
    method: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
    mut parse: impl FnMut(Node<'_>) -> Option<T>,
) -> BTreeMap<String, T> {
    let mut out = BTreeMap::new();
    let mut stack = vec![method];
    while let Some(node) = stack.pop() {
        if node.kind() == "variable_declarator" {
            if let Some((name, expr)) = declarator_name_and_expr(node, source) {
                if eval_path_template(expr, source, bindings).is_some() {
                    out.remove(&name);
                } else if !is_sink_call(expr, source) && !is_temp_path(expr, source) {
                    if let Some(val) = parse(expr) {
                        out.insert(name, val);
                    } else if expr.kind() == "identifier" {
                        if let Some(val) = out.get(&clean_ident(expr, source)).cloned() {
                            out.insert(name, val);
                        }
                    }
                }
            }
        }
        let mut c = node.walk();
        let start = stack.len();
        stack.extend(node.named_children(&mut c));
        stack[start..].reverse();
    }
    out
}

fn collect_local_delegates(
    method: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> BTreeMap<String, HelperDelegate> {
    collect_locals(method, source, bindings, |expr| {
        parse_delegate(expr, source, bindings)
    })
}

fn record_sink_arg(
    arg: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
    local_calls: &BTreeMap<String, CSharpPathHelperCall>,
    facts: &mut CSharpFileReadFacts,
) {
    if is_temp_path(arg, source) {
        return;
    }
    if let Some(path) = eval_path_template(arg, source, bindings).and_then(|t| t.as_literals()) {
        facts.direct_paths.push(path);
        return;
    }
    if arg.kind() == "invocation_expression" {
        if let Some(call) = build_helper_call(arg, source, bindings, true) {
            facts.helper_calls.push(call);
        }
    } else if arg.kind() == "identifier" {
        if let Some(call) = local_calls.get(&clean_ident(arg, source)) {
            facts.helper_calls.push(call.clone());
        }
    }
}

fn build_helper_call(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
    inside_sink: bool,
) -> Option<CSharpPathHelperCall> {
    let (receiver, name) = split_call_target(node.child_by_field_name("function")?, source)?;
    let args: Vec<_> = call_arg_nodes(node)
        .into_iter()
        .map(|arg| eval_arg_literals(arg, source, bindings))
        .collect();
    if !inside_sink && args.iter().all(Option::is_none) {
        return None;
    }
    Some(CSharpPathHelperCall {
        receiver,
        name,
        args,
        inside_sink,
    })
}
