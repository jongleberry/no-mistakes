use super::eval::{eval_children_list, eval_path_template};
use super::syntax::call_arg_nodes;
use super::syntax::split_call_target;
use super::{clean_ident, PathPart, PathTemplate};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) fn collect_local_bindings(
    method: Node<'_>,
    source: &str,
    mut bindings: BTreeMap<String, PathTemplate>,
) -> BTreeMap<String, PathTemplate> {
    let mut stack = vec![method];
    while let Some(node) = stack.pop() {
        if node.kind() == "variable_declarator" {
            record_declarator(node, source, &mut bindings);
        }
        let mut c = node.walk();
        let start = stack.len();
        stack.extend(node.named_children(&mut c));
        stack[start..].reverse();
    }
    collect_foreach_appends(method, source, &mut bindings);
    bindings
}

pub(super) fn declarator_name_and_expr<'a>(
    node: Node<'a>,
    source: &str,
) -> Option<(String, Node<'a>)> {
    let name = node.child_by_field_name("name")?;
    let init = node
        .child_by_field_name("initializer")
        .or_else(|| {
            let mut c = node.walk();
            let found = node
                .named_children(&mut c)
                .find(|n| n.kind() == "equals_value_clause");
            found
        })
        .or_else(|| {
            // tree-sitter-c-sharp attaches the initializer expression directly as
            // the second named child of `variable_declarator` (no wrapper node).
            node.named_child(1)
        })?;
    let expr = if init.kind() == "equals_value_clause" {
        init.named_child(0)?
    } else {
        init
    };
    Some((clean_ident(name, source), expr))
}

fn record_declarator(node: Node<'_>, source: &str, bindings: &mut BTreeMap<String, PathTemplate>) {
    let Some((name, expr)) = declarator_name_and_expr(node, source) else {
        return;
    };
    let val = eval_path_template(expr, source, bindings)
        .or_else(|| eval_list_creation(expr, source, bindings));
    if let Some(val) = val {
        bindings.insert(name, val);
    }
}

fn eval_list_creation(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    if node.kind() != "object_creation_expression" {
        return None;
    }
    let mut c = node.walk();
    let init = node
        .named_children(&mut c)
        .find(|n| n.kind() == "initializer_expression")?;
    eval_children_list(init, source, bindings)
}

/// Handles `var parts = new List<string> { "App" }; foreach (var p in relativeParts) { ... parts.Add(p); }`.
fn collect_foreach_appends(
    method: Node<'_>,
    source: &str,
    bindings: &mut BTreeMap<String, PathTemplate>,
) {
    let mut stack = vec![method];
    while let Some(node) = stack.pop() {
        if node.kind() == "foreach_statement" {
            if let (Some(item), Some(coll), Some(body)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
                node.child_by_field_name("body"),
            ) {
                if let Some(added) = bindings.get(&clean_ident(coll, source)).cloned() {
                    let item_name = clean_ident(item, source);
                    record_list_adds(body, source, &item_name, &added, bindings);
                }
            }
        }
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            stack.push(child);
        }
    }
}

fn record_list_adds(
    body: Node<'_>,
    source: &str,
    item_name: &str,
    added: &PathTemplate,
    bindings: &mut BTreeMap<String, PathTemplate>,
) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "invocation_expression" {
            if let Some((Some(list), name)) = node
                .child_by_field_name("function")
                .and_then(|f| split_call_target(f, source))
            {
                if name == "Add" {
                    let args = call_arg_nodes(node);
                    if args.len() == 1 && clean_ident(args[0], source) == item_name {
                        if let Some(entry) = bindings.get_mut(&list) {
                            entry.parts.extend(added.parts.iter().cloned());
                        }
                    }
                }
            }
        }
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            stack.push(child);
        }
    }
}

pub(super) fn node_params(method: Node<'_>, source: &str) -> BTreeMap<String, PathTemplate> {
    let mut params = BTreeMap::new();
    let Some(list) = method.child_by_field_name("parameters") else {
        return params;
    };
    let mut cursor = list.walk();
    let mut idx = 0usize;
    let mut pending_array = false;
    for child in list.named_children(&mut cursor) {
        if child.kind() == "parameter" {
            pending_array = false;
            if let Some(name) = child.child_by_field_name("name") {
                let is_array = child
                    .child_by_field_name("type")
                    .is_some_and(|t| t.kind() == "array_type")
                    || source[child.byte_range()].contains("params ");
                let part = if is_array {
                    PathPart::RestParams(idx)
                } else {
                    PathPart::Param(idx)
                };
                params.insert(
                    clean_ident(name, source),
                    PathTemplate { parts: vec![part] },
                );
            }
            idx += 1;
        } else if child.kind() == "array_type" {
            pending_array = true;
        } else if child.kind() == "identifier" && pending_array {
            pending_array = false;
            params.insert(
                clean_ident(child, source),
                PathTemplate {
                    parts: vec![PathPart::RestParams(idx)],
                },
            );
            idx += 1;
        }
    }
    params
}

pub(super) fn param_names(method: Node<'_>, source: &str) -> Vec<String> {
    let Some(list) = method.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let mut c = list.walk();
    list.named_children(&mut c)
        .filter(|n| n.kind() == "parameter")
        .filter_map(|n| {
            n.child_by_field_name("name")
                .map(|id| clean_ident(id, source))
        })
        .collect()
}
