use super::calls::handle_call;
use super::env::{eval_receiver, is_router_type, seed_params, GoHelper, RouterState, RETURN_SLOT};
use super::link::{populate_file_meta, GoExportedHelper, GoFileHttpSummary, GoHelperCall, GoLocalGap};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Tree};

#[derive(Default)]
pub(super) struct WalkSink {
    pub(super) active: HashSet<(Option<String>, String)>,
    pub(super) mounted: HashSet<(Option<String>, String)>,
    pub(super) owners: Vec<(Option<String>, Option<usize>)>,
    pub(super) owner_aliases: Vec<(String, Option<String>)>,
    pub(super) mounted_locals: HashMap<String, Vec<NativeRouteFact>>,
    pub(super) pending_roots: HashSet<NativeRouteFact>,
    pub(super) gaps: Vec<usize>,
    pub(super) local_gaps: Vec<GoLocalGap>,
    pub(super) calls: Vec<GoHelperCall>,
    pub(super) caller: Option<(Option<String>, String)>,
    pub(super) inlining: bool,
    pub(super) var_types: HashMap<String, (Option<String>, String)>,
    pub(super) returned_vars: HashSet<String>,
    pub(super) tracked_returns: HashSet<String>,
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
    let (mut out, mut sink, mut top_env) = (Vec::new(), WalkSink::default(), HashMap::new());
    let top_nodes: Vec<_> = root.named_children(&mut root.walk()).collect();
    let mut groups = Vec::new();
    for child in top_nodes {
        if matches!(child.kind(), "function_declaration" | "method_declaration") {
            let Some(body) = child.child_by_field_name("body") else {
                continue;
            };
            let is_method = child.kind() == "method_declaration";
            let returns_router = child
                .child_by_field_name("result")
                .and_then(|r| source.get(r.byte_range()))
                .is_some_and(is_router_type);
            let receiver_type =
                is_method.then(|| super::fields::extract_receiver_type(child, source)).flatten();
            let raw_name = child
                .child_by_field_name("name")
                .map(|n| &source[n.byte_range()]);
            // Methods can share a function name but cannot be called as package helpers.
            let export_key = match (is_method, returns_router, raw_name) {
                (false, _, Some(n)) if helpers.contains_key(n) => Some((None, n)),
                (true, true, Some(n)) => receiver_type.clone().map(|ty| (Some(ty), n)),
                _ => None,
            };
            let mut routes = Vec::new();
            let mut env = seed_params(child, source);
            super::fields::seed(child, source, &fields, &mut env);
            sink.var_types = super::fields::seed_var_types(child, source);
            sink.returned_vars = if returns_router {
                super::mount_call::returned_identifiers(body, source)
            } else {
                HashSet::new()
            };
            sink.tracked_returns.clear();
            let prev_owners = std::mem::take(&mut sink.owners);
            sink.mounted_locals.clear();
            sink.caller = export_key.as_ref().map(|(r, n)| (r.clone(), (*n).to_owned()));
            visit_node(body, source, &helpers, &mut env, 0, &mut sink, &mut routes);
            sink.caller = None;
            let unknown_return = returns_router
                && super::mount_call::has_unknown_return(body, source, &sink.tracked_returns);
            let owners = std::mem::replace(&mut sink.owners, prev_owners);
            groups.push((export_key, routes, owners, unknown_return));
        } else {
            visit_node(child, source, &helpers, &mut top_env, 0, &mut sink, &mut out);
        }
    }
    for (export_key, routes, owners, unknown_return) in groups {
        let locally_mounted = export_key
            .as_ref()
            .is_some_and(|(r, n)| sink.mounted.contains(&(r.clone(), (*n).to_owned())));
        if let Some((r, n)) = export_key {
            summary.helpers.push(GoExportedHelper {
                receiver_type: r,
                name: n.to_owned(),
                routes: parameter_routes(&routes, owners),
                locally_mounted,
                unknown_return,
            });
        }
        if !locally_mounted {
            out.extend(routes.into_iter().filter(|r| !sink.pending_roots.contains(r)));
        }
    }
    summary.gaps = sink.gaps;
    summary.local_gaps = sink.local_gaps;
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
                for (name, binding) in assignment_bindings(left, right, source, env, sink) {
                    if node.kind() == "short_var_declaration" {
                        locals.insert(name.clone());
                    }
                    env.insert(name, binding);
                }
            }
        }
        "var_spec" => {
            visit_var_spec(node, source, env, locals, sink);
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
                    child, source, helpers, &mut block_env, &mut block_locals, depth, sink, out,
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
