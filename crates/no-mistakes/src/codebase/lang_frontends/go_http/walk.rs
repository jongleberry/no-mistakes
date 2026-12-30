use super::calls::handle_call;
use super::env::{eval_receiver, is_router_type, seed_params, GoHelper, RouterState};
use super::link::{populate_file_meta, GoExportedHelper, GoFileHttpSummary, GoHelperCall};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Tree};

pub(super) struct WalkSink {
    pub(super) mounted: HashSet<String>,
    pub(super) owners: Vec<Option<String>>,
    pub(super) calls: Vec<GoHelperCall>,
    pub(super) caller: Option<String>,
}

pub(super) fn extract_with_summary(
    tree: &Tree,
    source: &str,
) -> (Vec<NativeRouteFact>, GoFileHttpSummary) {
    let root = tree.root_node();
    let helpers = collect_helpers(root, source);
    let fields = super::fields::collect(root, source);
    let mut summary = GoFileHttpSummary::default();
    populate_file_meta(tree, source, &mut summary);
    let mut out = Vec::new();
    let mut sink = WalkSink {
        mounted: HashSet::new(),
        owners: Vec::new(),
        calls: Vec::new(),
        caller: None,
    };
    let mut top_env = HashMap::new();
    let mut cursor = root.walk();
    let top_nodes: Vec<_> = root.named_children(&mut cursor).collect();
    let mut groups = Vec::new();
    for child in top_nodes {
        if matches!(child.kind(), "function_declaration" | "method_declaration") {
            if let Some(body) = child.child_by_field_name("body") {
                let mut routes = Vec::new();
                let mut env = seed_params(child, source);
                super::fields::seed(child, source, &fields, &mut env);
                let name = child
                    .child_by_field_name("name")
                    .map(|n| &source[n.byte_range()]);
                let prev_owners = std::mem::take(&mut sink.owners);
                sink.caller = name.filter(|n| helpers.contains_key(*n)).map(str::to_owned);
                visit_node(body, source, &helpers, &mut env, 0, &mut sink, &mut routes);
                sink.caller = None;
                sink.owners = prev_owners;
                groups.push((name, routes));
            }
        } else {
            visit_node(
                child,
                source,
                &helpers,
                &mut top_env,
                0,
                &mut sink,
                &mut out,
            );
        }
    }
    for (name, routes) in groups {
        let locally_mounted = name.is_some_and(|n| sink.mounted.contains(n));
        if let Some(n) = name.filter(|n| helpers.contains_key(*n)) {
            summary.helpers.push(GoExportedHelper {
                name: n.to_owned(),
                routes: routes.clone(),
                locally_mounted,
            });
        }
        if !locally_mounted {
            out.extend(routes);
        }
    }
    summary.calls = sink.calls;
    (out, summary)
}

fn collect_helpers<'a>(root: Node<'a>, source: &str) -> HashMap<String, GoHelper<'a>> {
    let mut helpers = HashMap::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() != "function_declaration" {
            continue;
        }
        let (Some(name), Some(body)) = (
            child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range())),
            child.child_by_field_name("body"),
        ) else {
            continue;
        };
        let returns_router = child
            .child_by_field_name("result")
            .and_then(|r| source.get(r.byte_range()))
            .is_some_and(is_router_type);
        let (param_index, param_name) = first_router_param(child, source);
        if !param_name.is_empty() || returns_router {
            helpers.insert(
                name.to_string(),
                GoHelper {
                    param_index,
                    param_name,
                    body,
                    returns_router,
                },
            );
        }
    }
    helpers
}

fn first_router_param(func: Node<'_>, source: &str) -> (usize, String) {
    let Some(params) = func.child_by_field_name("parameters") else {
        return (0, String::new());
    };
    let mut pc = params.walk();
    let mut arg_idx = 0;
    for param in params
        .named_children(&mut pc)
        .filter(|n| n.kind() == "parameter_declaration")
    {
        let ty = param
            .child_by_field_name("type")
            .and_then(|t| source.get(t.byte_range()))
            .unwrap_or("");
        let mut inner = param.walk();
        let names: Vec<_> = param.children_by_field_name("name", &mut inner).collect();
        if is_router_type(ty) {
            if let Some(n) = names.first() {
                return (
                    arg_idx,
                    source.get(n.byte_range()).unwrap_or("").to_string(),
                );
            }
        }
        arg_idx += names.len().max(1);
    }
    (0, String::new())
}

pub(super) fn visit_node(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    match node.kind() {
        "short_var_declaration" | "assignment_statement" => {
            if let (Some(left), Some(right)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) {
                if let (Some(lhs), Some(rhs)) = (left.named_child(0), right.named_child(0)) {
                    if lhs.kind() == "identifier" {
                        let state = eval_receiver(rhs, source, env);
                        if let Some(name) = source.get(lhs.byte_range()) {
                            let binding = super::constructors::router_owner(rhs, source, env)
                                .filter(|owner| *owner != name && rhs.kind() != "identifier")
                                .filter(|_| matches!(state, RouterState::Prefix(_)))
                                .map_or(state, |owner| RouterState::Inline(owner.to_owned()));
                            env.insert(name.to_string(), binding);
                        }
                    }
                }
            }
        }
        "block" => {
            let mut block_env = env.clone();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node(child, source, helpers, &mut block_env, depth, sink, out);
            }
        }
        "call_expression" => handle_call(node, source, helpers, env, depth, sink, out),
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node(child, source, helpers, env, depth, sink, out);
            }
        }
    }
}
