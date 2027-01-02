use super::anchors::is_temp_path;
use super::bindings::{collect_local_bindings, declarator_name_and_expr};
use super::eval::eval_path_template;
use super::parameters::{bindings, parameters};
use super::sinks::{is_sink_call, sink_arg};
use super::syntax::{collect_method_calls, inline_data_rows, parse_delegate, return_expression};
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
    let params = parameters(method, source);
    let bindings = collect_local_bindings(method, source, bindings(&params, None));
    let local_delegates = collect_local_delegates(method, source, &bindings);
    let mut template = None;
    let mut delegate = None;
    let mut calls = Vec::new();
    collect_method_calls(method, &mut calls);
    // Calls are in preorder. A wrapping reader consumes a stream, not its path.
    let path = calls
        .into_iter()
        .filter_map(|n| sink_arg(n, source))
        .find(|arg| !is_sink_call(*arg, source));
    let is_reader = path.is_some();
    let target_expr = path.or_else(|| return_expression(method));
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
        params,
        owner: owner.map(str::to_owned),
        name,
        is_reader,
        template,
        delegate,
    })
}

pub(super) fn collect_method_reads(
    method: Node<'_>,
    source: &str,
    facts: &mut CSharpFileReadFacts,
) {
    let rows = inline_data_rows(method, source);
    let params = parameters(method, source);
    let mut nodes = Vec::new();
    collect_method_calls(method, &mut nodes);
    let fallback = rows.is_empty().then_some(None);
    for row in rows.into_iter().map(Some).chain(fallback) {
        let seed = bindings(&params, row);
        let bindings = &collect_local_bindings(method, source, seed);
        let local_calls = collect_locals(method, source, bindings, |expr| {
            build_helper_call(expr, source, bindings, true)
        });
        for &node in &nodes {
            if let Some(arg) = sink_arg(node, source) {
                record_sink_arg(arg, source, bindings, &local_calls, facts);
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
    if let Some(template) = eval_path_template(arg, source, bindings) {
        let paths = template.literal_paths();
        if !paths.is_empty() {
            facts.direct_paths.extend(paths);
            return;
        }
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
    Some(CSharpPathHelperCall {
        call: parse_delegate(node, source, bindings)?,
        inside_sink,
    })
}
