use super::calls::handle_call;
use super::env::{eval_receiver, is_router_type, seed_params, GoHelper, RouterState};
use super::link::{populate_file_meta, GoExportedHelper, GoFileHttpSummary, GoHelperCall};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Tree};

pub(super) struct WalkSink {
    pub(super) active: HashSet<String>,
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
        active: HashSet::new(),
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

include!("walk_helpers.rs");

pub(super) fn visit_node(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let mut locals = HashSet::new();
    visit_node_scoped(node, source, helpers, env, &mut locals, depth, sink, out);
}

#[expect(
    clippy::too_many_arguments,
    reason = "Tracks block-local Go declarations separately from outer assignments"
)]
fn visit_node_scoped(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    locals: &mut HashSet<String>,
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
                            if node.kind() == "short_var_declaration" {
                                locals.insert(name.to_string());
                            }
                            env.insert(name.to_string(), binding);
                        }
                    }
                }
            }
        }
        "var_spec" => {
            let mut cursor = node.walk();
            let names: Vec<_> = node
                .children_by_field_name("name", &mut cursor)
                .filter_map(|n| source.get(n.byte_range()))
                .collect();
            let values = node.child_by_field_name("value");
            let states: Vec<_> = (0u32..)
                .take(names.len())
                .map(|i| match values {
                    Some(v) => v.named_child(i).map_or(RouterState::NotRouter, |rhs| {
                        eval_receiver(rhs, source, env)
                    }),
                    None => super::fields::declared_router(
                        node.child_by_field_name("type")
                            .and_then(|t| source.get(t.byte_range()))
                            .unwrap_or(""),
                    ),
                })
                .collect();
            for (name, state) in names.into_iter().zip(states) {
                locals.insert(name.to_string());
                env.insert(name.to_string(), state);
            }
        }
        "block"
        | "if_statement"
        | "for_statement"
        | "expression_switch_statement"
        | "type_switch_statement"
        | "expression_case"
        | "type_case"
        | "default_case" => {
            let mut block_env = env.clone();
            let mut block_locals = HashSet::new();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node_scoped(
                    child,
                    source,
                    helpers,
                    &mut block_env,
                    &mut block_locals,
                    depth,
                    sink,
                    out,
                );
            }
            for (k, v) in block_env {
                if !block_locals.contains(&k) && env.get(&k) != Some(&v) {
                    env.insert(k, v);
                }
            }
        }
        "call_expression" => handle_call(node, source, helpers, env, depth, sink, out),
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node_scoped(child, source, helpers, env, locals, depth, sink, out);
            }
        }
    }
}
