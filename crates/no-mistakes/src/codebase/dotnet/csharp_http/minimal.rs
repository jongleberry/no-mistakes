use super::helpers::{invocation_args, is_handler_expr, line_of, string_literal_value};
use super::minimal_env::{
    collect_helpers, endpoint_scope, eval_builder_expr, seed_method_params, visit_var_decl,
    BuilderState, HelperMethod,
};
use crate::codebase::lang_frontends::{join_route_prefix, normalize_route_path, NativeRouteFact};
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

pub(super) fn extract(tree: &Tree, source: &str) -> Vec<NativeRouteFact> {
    let root = tree.root_node();
    let helpers = collect_helpers(root, source);
    let mut out = Vec::new();
    let mut top_env = HashMap::new();
    let mut methods = Vec::new();
    collect_top_level_stmts(root, source, &helpers, &mut top_env, &mut out, &mut methods);
    let mounted: std::collections::HashSet<_> = helpers
        .values()
        .filter(|h| h.mounted.get())
        .map(|h| h.body.id())
        .collect();
    for (id, routes) in methods {
        if !mounted.contains(&id) {
            out.extend(routes);
        }
    }
    out
}

fn collect_top_level_stmts(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, HelperMethod<'_>>,
    env: &mut HashMap<String, BuilderState>,
    out: &mut Vec<NativeRouteFact>,
    methods: &mut Vec<(usize, Vec<NativeRouteFact>)>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "method_declaration" => {
                let mut method_env = seed_method_params(child, source);
                if let Some(body) = child.child_by_field_name("body") {
                    let mut routes = Vec::new();
                    visit_stmt(body, source, helpers, &mut method_env, 0, &mut routes);
                    methods.push((body.id(), routes));
                }
            }
            "namespace_declaration"
            | "file_scoped_namespace_declaration"
            | "class_declaration"
            | "record_declaration"
            | "declaration_list" => {
                collect_top_level_stmts(child, source, helpers, env, out, methods);
            }
            "global_statement" | "local_declaration_statement" | "expression_statement" => {
                visit_stmt(child, source, helpers, env, 0, out);
            }
            _ => {}
        }
    }
}

fn visit_stmt(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, HelperMethod<'_>>,
    env: &mut HashMap<String, BuilderState>,
    depth: usize,
    out: &mut Vec<NativeRouteFact>,
) {
    match node.kind() {
        "local_declaration_statement" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "variable_declaration" {
                    visit_stmt(child, source, helpers, env, depth, out);
                    visit_var_decl(child, source, env);
                }
            }
        }
        "invocation_expression" => handle_invocation(node, source, helpers, env, depth, out),
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_stmt(child, source, helpers, env, depth, out);
            }
        }
    }
}

fn handle_invocation(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, HelperMethod<'_>>,
    env: &HashMap<String, BuilderState>,
    depth: usize,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let args = invocation_args(node);
    if func.kind() == "member_access_expression" {
        let member = func
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            .unwrap_or("");
        if let Some(method) = map_http_method(member) {
            record_map_call(node, func, &args, method, source, env, out);
            return;
        }
    }
    let callee = match func.kind() {
        "identifier" => source.get(func.byte_range()),
        "member_access_expression" => func
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range())),
        _ => None,
    };
    let Some(helper) = callee.and_then(|c| helpers.get(c)) else {
        let mut scope = env.clone();
        visit_stmt(func, source, helpers, &mut scope, depth, out);
        for arg in args {
            let mut local = endpoint_scope(func, arg, source, env);
            visit_stmt(arg, source, helpers, &mut local, depth, out);
        }
        return;
    };
    if depth >= 4 {
        return;
    }
    let Some(arg) = args.get(helper.param_index) else {
        return;
    };
    let BuilderState::Prefix(prefix) = eval_builder_expr(*arg, source, env) else {
        return;
    };
    let mut sub_env = HashMap::new();
    sub_env.insert(helper.param_name.clone(), BuilderState::Prefix(prefix));
    helper.mounted.set(true);
    visit_stmt(helper.body, source, helpers, &mut sub_env, depth + 1, out);
}

fn record_map_call(
    node: Node<'_>,
    func: Node<'_>,
    args: &[Node<'_>],
    method: &str,
    source: &str,
    env: &HashMap<String, BuilderState>,
    out: &mut Vec<NativeRouteFact>,
) {
    let (Some(recv), Some(path_node), Some(handler_node)) = (
        func.child_by_field_name("expression"),
        args.first(),
        args.get(1),
    ) else {
        return;
    };
    let (BuilderState::Prefix(base), Some(raw_path), Some(handler)) = (
        eval_builder_expr(recv, source, env),
        string_literal_value(*path_node, source),
        is_handler_expr(*handler_node, source),
    ) else {
        return;
    };
    let path = if base.is_empty() {
        normalize_route_path(&raw_path)
    } else {
        join_route_prefix(&base, &raw_path)
    };
    out.push(NativeRouteFact {
        method: method.to_string(),
        path,
        handler,
        line: line_of(node),
        implicit_head: false,
    });
}

fn map_http_method(name: &str) -> Option<&'static str> {
    match name {
        "MapGet" => Some("GET"),
        "MapPost" => Some("POST"),
        "MapPut" => Some("PUT"),
        "MapPatch" => Some("PATCH"),
        "MapDelete" => Some("DELETE"),
        _ => None,
    }
}
