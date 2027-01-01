use super::bindings::{collect_local_bindings, node_params, param_names};
use super::eval::{eval_arg_literals, eval_path_template, is_temp_path};
use super::syntax::{
    call_arg_nodes, collect_method_calls, inline_data_rows, is_sink_call, parse_delegate,
    return_expression, split_call_target,
};
use super::{
    clean_ident, CSharpFileReadFacts, CSharpPathHelper, CSharpPathHelperCall, DelegateArg,
    HelperDelegate, PathTemplate,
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
            delegate = parse_delegate(expr, source, &bindings);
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

pub(super) fn resolve_local_delegates(helpers: &mut [CSharpPathHelper]) {
    for _ in 0..6 {
        let mut changed = false;
        let snapshot: Vec<CSharpPathHelper> = helpers.to_vec();
        for helper in helpers.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            if let Some((resolved, reader)) = helper
                .delegate
                .as_ref()
                .and_then(|d| resolve_delegate(d, &snapshot))
            {
                helper.template = Some(resolved);
                helper.is_reader |= reader;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

fn resolve_delegate(
    delegate: &HelperDelegate,
    helpers: &[CSharpPathHelper],
) -> Option<(PathTemplate, bool)> {
    let target = helpers.iter().find(|candidate| {
        candidate.name == delegate.name
            && candidate.template.is_some()
            && (delegate.receiver.is_none()
                || candidate.owner.as_deref() == delegate.receiver.as_deref())
    })?;
    let mut resolved_args = Vec::with_capacity(delegate.args.len());
    let mut reader = target.is_reader;
    for arg in &delegate.args {
        let value = match arg {
            Some(DelegateArg::Template(t)) => Some(t.clone()),
            Some(DelegateArg::Call(call)) => resolve_delegate(call, helpers).map(|(t, r)| {
                reader |= r;
                t
            }),
            None => None,
        };
        resolved_args.push(value);
    }
    Some((target.template.as_ref()?.compose(&resolved_args)?, reader))
}

pub(super) fn collect_method_reads(
    _owner: Option<&str>,
    method: Node<'_>,
    source: &str,
    facts: &mut CSharpFileReadFacts,
) {
    let base_bindings = collect_local_bindings(method, source, node_params(method, source));
    let rows = inline_data_rows(method, source);
    let binding_sets: Vec<BTreeMap<String, PathTemplate>> = if rows.is_empty() {
        vec![base_bindings]
    } else {
        let params = param_names(method, source);
        rows.into_iter()
            .map(|row| {
                let mut bound = base_bindings.clone();
                for (name, value) in params.iter().zip(row) {
                    bound.insert(name.clone(), PathTemplate::from_literals(vec![value]));
                }
                bound
            })
            .collect()
    };
    let mut nodes = Vec::new();
    collect_method_calls(method, &mut nodes);
    for bindings in &binding_sets {
        for &node in &nodes {
            if is_sink_call(node, source) {
                if let Some(arg) = call_arg_nodes(node).first().copied() {
                    record_sink_arg(arg, source, bindings, facts);
                }
            } else if node.kind() == "invocation_expression" {
                if let Some(call) = build_helper_call(node, source, bindings, false) {
                    facts.helper_calls.push(call);
                }
            }
        }
    }
}

fn record_sink_arg(
    arg: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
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
