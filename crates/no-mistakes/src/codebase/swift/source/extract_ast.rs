use crate::codebase::lang_frontends::declaration_lines::{declaration_records, DeclarationRecords};
use tree_sitter::Node;

/// Extracts Swift declarations visible outside the declaring file from the
/// syntax tree: top-level declarations, direct members of visible types and
/// extensions, and `private(set)` / `fileprivate(set)` properties. Function
/// bodies, local `let`/`var` bindings, and `private` / `fileprivate`
/// declarations are skipped.
pub(super) fn extract_ast_declarations(root: Node<'_>, source: &str) -> DeclarationRecords {
    let mut items = Vec::new();
    walk_container(root, source, true, &mut items);
    declaration_records(source, items)
}

fn walk_container(
    container: Node<'_>,
    source: &str,
    default_visible: bool,
    items: &mut Vec<(String, usize, &'static str)>,
) {
    let mut cursor = container.walk();
    for node in container.named_children(&mut cursor) {
        match node.kind() {
            "class_declaration" => visit_class_or_extension(node, source, default_visible, items),
            "protocol_declaration" => visit_protocol(node, source, default_visible, items),
            "typealias_declaration" => {
                if is_visible(node, source, default_visible) {
                    if let Some((name, start)) = type_decl_name(node, source) {
                        items.push((name, start, "type"));
                    }
                }
            }
            "macro_declaration" => {
                if is_visible(node, source, default_visible) {
                    let mut mc = node.walk();
                    if let Some(name_node) = node
                        .named_children(&mut mc)
                        .find(|child| child.kind() == "simple_identifier")
                    {
                        push_ident(name_node, source, "macro", items);
                    };
                }
            }
            "function_declaration" | "protocol_function_declaration" => {
                if is_visible(node, source, default_visible) {
                    if let Some(name_node) = node.child_by_field_name("name") {
                        push_ident(name_node, source, "function", items);
                    }
                }
            }
            "property_declaration" | "protocol_property_declaration" => {
                if is_visible(node, source, default_visible) {
                    visit_property(node, source, items);
                }
            }
            _ => {}
        }
    }
}

fn visit_class_or_extension(
    node: Node<'_>,
    source: &str,
    default_visible: bool,
    items: &mut Vec<(String, usize, &'static str)>,
) {
    let decl_kind = node
        .child_by_field_name("declaration_kind")
        .map(|k| k.kind());
    let is_ext = decl_kind == Some("extension");
    let visible = is_visible(node, source, default_visible);
    if !visible && !is_ext {
        return;
    }
    let kind = match decl_kind {
        Some("struct") => "struct",
        Some("class" | "actor") => "class",
        Some("enum") => "enum",
        Some("extension") => "type",
        _ => "declaration",
    };
    if visible {
        if let Some((name, start)) = type_decl_name(node, source) {
            items.push((name, start, kind));
        }
    }
    if let Some(body) = node.child_by_field_name("body") {
        let member_default = if is_ext { visible } else { true };
        walk_container(body, source, member_default, items);
    }
}

fn visit_protocol(
    node: Node<'_>,
    source: &str,
    default_visible: bool,
    items: &mut Vec<(String, usize, &'static str)>,
) {
    if !is_visible(node, source, default_visible) {
        return;
    }
    if let Some((name, start)) = type_decl_name(node, source) {
        items.push((name, start, "interface"));
    }
    if let Some(body) = node.child_by_field_name("body") {
        walk_container(body, source, true, items);
    }
}

fn visit_property(node: Node<'_>, source: &str, items: &mut Vec<(String, usize, &'static str)>) {
    let kind = property_kind(node, source);
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "pattern" {
            collect_pattern_idents(child, source, kind, items);
        }
    }
}

fn property_kind(node: Node<'_>, source: &str) -> &'static str {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "value_binding_pattern" {
            if let Some(m) = child.child_by_field_name("mutability") {
                return if m.kind() == "let" { "let" } else { "var" };
            }
            return if source[child.byte_range()].trim() == "let" {
                "let"
            } else {
                "var"
            };
        }
    }
    // `protocol_property_declaration` puts `let`/`var` inside the `pattern` field.
    if let Some(name) = node.child_by_field_name("name") {
        let mut nc = name.walk();
        if name.children(&mut nc).any(|c| {
            c.kind() == "let"
                || (c.kind() == "value_binding_pattern" && source[c.byte_range()].trim() == "let")
        }) {
            return "let";
        }
    }
    "var"
}

fn collect_pattern_idents(
    node: Node<'_>,
    source: &str,
    kind: &'static str,
    items: &mut Vec<(String, usize, &'static str)>,
) {
    match node.kind() {
        "pattern" => {
            if let Some(bound) = node.child_by_field_name("bound_identifier") {
                push_ident(bound, source, kind, items);
                return;
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_pattern_idents(child, source, kind, items);
            }
        }
        "tuple_pattern" | "pattern_item" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_pattern_idents(child, source, kind, items);
            }
        }
        "simple_identifier" => push_ident(node, source, kind, items),
        _ => {}
    }
}

include!("extract_ast_helpers.rs");
