use super::routes_env::{collect_helpers, seed_params};
pub(super) use super::routes_env::{eval_builder, BuilderState, SwiftHelper};
use crate::codebase::lang_frontends::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

pub(super) fn extract(tree: &Tree, source: &str) -> Vec<NativeRouteFact> {
    let root = tree.root_node();
    let helpers = collect_helpers(root, source);
    let mut groups = Vec::new();
    let mut stack = vec![root];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "function_declaration" {
            if let Some(body) = cur.child_by_field_name("body") {
                let mut env = seed_params(cur, source);
                let mut out = Vec::new();
                visit_node(body, source, &helpers, &mut env, 0, &mut out);
                groups.push((body, out));
            }
            continue;
        }
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
    }
    let mounted: std::collections::HashSet<_> = helpers
        .values()
        .filter(|h| h.mounted.get())
        .map(|h| h.body.id())
        .collect();
    let mut out: Vec<_> = groups
        .into_iter()
        .filter(|(body, _)| !mounted.contains(&body.id()))
        .flat_map(|(_, routes)| routes)
        .collect();
    out.sort();
    out.dedup();
    out
}

pub(super) fn visit_node(
    node: Node<'_>,
    source: &str,
    helpers: &HashMap<String, SwiftHelper<'_>>,
    env: &mut HashMap<String, BuilderState>,
    depth: usize,
    out: &mut Vec<NativeRouteFact>,
) {
    match node.kind() {
        "property_declaration" => {
            let name = node
                .named_children(&mut node.walk())
                .find(|n| n.kind() == "pattern")
                .and_then(|p| source.get(p.byte_range()))
                .map(|s| s.trim().to_string());
            let init = node.named_children(&mut node.walk()).last();
            if let (Some(name), Some(init)) = (name, init) {
                let state = eval_builder(init, source, env);
                env.insert(name, state);
            }
        }
        "call_expression" => super::routes_calls::handle(node, source, helpers, env, depth, out),
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit_node(child, source, helpers, env, depth, out);
            }
        }
    }
}
