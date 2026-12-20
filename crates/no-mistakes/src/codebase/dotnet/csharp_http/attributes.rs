use super::helpers::{attr_first_positional_literal, attr_last_name, join_or_normalize, line_of};
use crate::codebase::lang_frontends::NativeRouteFact;
use tree_sitter::{Node, Tree};

pub(super) fn extract(tree: &Tree, source: &str) -> Vec<NativeRouteFact> {
    let mut out = Vec::new();
    walk_node(tree.root_node(), source, &[], false, &mut out);
    out
}

fn walk_node(
    node: Node<'_>,
    source: &str,
    class_prefix: &[String],
    class_prefix_tainted: bool,
    out: &mut Vec<NativeRouteFact>,
) {
    match node.kind() {
        "class_declaration" | "record_declaration" => {
            let (prefixes, tainted) = extract_class_route_prefix(node, source);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_node(
                    child,
                    source,
                    &prefixes,
                    tainted && prefixes.is_empty(),
                    out,
                );
            }
        }
        "method_declaration" => {
            extract_method_routes(node, source, class_prefix, class_prefix_tainted, out);
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_node(child, source, class_prefix, class_prefix_tainted, out);
            }
        }
    }
}

fn extract_class_route_prefix(node: Node<'_>, source: &str) -> (Vec<String>, bool) {
    let mut prefix = Vec::new();
    let mut tainted = false;
    for attr in attribute_nodes(node) {
        let Some(name) = attr_last_name(attr, source) else {
            continue;
        };
        let short = name.strip_suffix("Attribute").unwrap_or(&name);
        if matches!(short, "Route" | "RoutePrefix") {
            match attr_first_positional_literal(attr, source) {
                Some(Some(val)) if !val.contains('[') && !val.contains(']') => {
                    prefix.push(val);
                }
                _ => {
                    tainted = true;
                }
            }
        }
    }
    (prefix, tainted)
}

fn extract_method_routes(
    node: Node<'_>,
    source: &str,
    class_prefix: &[String],
    class_prefix_tainted: bool,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let Some(handler) = source.get(name_node.byte_range()) else {
        return;
    };
    let templates: Vec<_> = attribute_nodes(node)
        .into_iter()
        .filter(|attr| {
            matches!(
                attr_last_name(*attr, source).as_deref(),
                Some("Route" | "RouteAttribute")
            )
        })
        .map(|attr| attr_first_positional_literal(attr, source).flatten())
        .collect();
    for attr in attribute_nodes(node) {
        let Some(attr_name) = attr_last_name(attr, source) else {
            continue;
        };
        let short = attr_name.strip_suffix("Attribute").unwrap_or(&attr_name);
        let Some(method) = http_attr_method(short) else {
            continue;
        };
        let verb_path = attr_first_positional_literal(attr, source);
        let inherited = verb_path.is_none() && templates.is_empty() && !class_prefix.is_empty();
        for path in templates
            .iter()
            .flatten()
            .map(String::as_str)
            .chain(verb_path.flatten().as_deref())
            .chain(inherited.then_some(""))
        {
            let absolute = path.starts_with('/') || path.starts_with("~/");
            if (!absolute && class_prefix_tainted) || path.contains(['[', ']']) {
                continue;
            }
            let prefixes = class_prefix.iter().map(|p| Some(p.as_str()));
            for prefix in prefixes
                .take(if absolute { 0 } else { class_prefix.len() })
                .chain((absolute || class_prefix.is_empty()).then_some(None))
            {
                let full_path = if absolute {
                    join_or_normalize(None, path.trim_start_matches('~'))
                } else if path.is_empty() {
                    join_or_normalize(None, prefix.unwrap_or_default())
                } else {
                    join_or_normalize(prefix, path)
                };
                out.push(NativeRouteFact {
                    method: method.to_string(),
                    path: full_path,
                    handler: handler.to_string(),
                    line: line_of(attr),
                    implicit_head: false,
                });
            }
        }
    }
}

fn attribute_nodes(node: Node<'_>) -> Vec<Node<'_>> {
    let mut attrs = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "attribute_list" {
            let mut inner = child.walk();
            attrs.extend(
                child
                    .named_children(&mut inner)
                    .filter(|n| n.kind() == "attribute"),
            );
        }
    }
    attrs
}

fn http_attr_method(name: &str) -> Option<&'static str> {
    match name {
        "HttpGet" => Some("GET"),
        "HttpPost" => Some("POST"),
        "HttpPut" => Some("PUT"),
        "HttpPatch" => Some("PATCH"),
        "HttpDelete" => Some("DELETE"),
        _ => None,
    }
}
