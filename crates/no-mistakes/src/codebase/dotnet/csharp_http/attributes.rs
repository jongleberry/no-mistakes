use super::helpers::{attr_first_positional_literal, attr_last_name, join_or_normalize, line_of};
use crate::codebase::lang_frontends::NativeRouteFact;
use tree_sitter::{Node, Tree};

pub(super) fn extract(tree: &Tree, source: &str) -> Vec<NativeRouteFact> {
    let mut out = Vec::new();
    walk_node(tree.root_node(), source, None, false, &mut out);
    out
}

fn walk_node(
    node: Node<'_>,
    source: &str,
    class_prefix: Option<&str>,
    class_prefix_tainted: bool,
    out: &mut Vec<NativeRouteFact>,
) {
    match node.kind() {
        "class_declaration" | "record_declaration" => {
            let (prefix, tainted) = extract_class_route_prefix(node, source);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_node(child, source, prefix.as_deref(), tainted, out);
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

fn extract_class_route_prefix(node: Node<'_>, source: &str) -> (Option<String>, bool) {
    let mut prefix = None;
    let mut tainted = false;
    for attr in attribute_nodes(node) {
        let Some(name) = attr_last_name(attr, source) else {
            continue;
        };
        let short = name.strip_suffix("Attribute").unwrap_or(&name);
        if matches!(short, "Route" | "RoutePrefix") {
            match attr_first_positional_literal(attr, source) {
                Some(Some(val)) if !val.contains('[') && !val.contains(']') => {
                    prefix = Some(val);
                }
                _ => {
                    tainted = true;
                    prefix = None;
                }
            }
        }
    }
    (prefix, tainted)
}

fn extract_method_routes(
    node: Node<'_>,
    source: &str,
    class_prefix: Option<&str>,
    class_prefix_tainted: bool,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let Some(handler) = source.get(name_node.byte_range()) else {
        return;
    };
    for attr in attribute_nodes(node) {
        let Some(attr_name) = attr_last_name(attr, source) else {
            continue;
        };
        let short = attr_name.strip_suffix("Attribute").unwrap_or(&attr_name);
        let Some(method) = http_attr_method(short) else {
            continue;
        };
        match attr_first_positional_literal(attr, source) {
            Some(Some(path)) => {
                if class_prefix_tainted {
                    continue;
                }
                let full_path = join_or_normalize(class_prefix, &path);
                out.push(NativeRouteFact {
                    method: method.to_string(),
                    path: full_path,
                    handler: handler.to_string(),
                    line: line_of(attr),
                });
            }
            None => {
                // Empty [HttpGet] inherits a proven static class-level [Route(...)].
                if !class_prefix_tainted {
                    if let Some(prefix) = class_prefix {
                        out.push(NativeRouteFact {
                            method: method.to_string(),
                            path: join_or_normalize(None, prefix),
                            handler: handler.to_string(),
                            line: line_of(attr),
                        });
                    }
                }
            }
            Some(None) => {}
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
