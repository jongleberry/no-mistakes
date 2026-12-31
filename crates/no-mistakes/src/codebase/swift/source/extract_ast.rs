use crate::codebase::lang_frontends::declaration_lines::{declaration_records, DeclarationRecords};
use crate::fx::FxHashSet;
use tree_sitter::Node;

/// Extracts Swift declarations visible outside the declaring file from the
/// syntax tree: top-level declarations, direct members of visible types and
/// extensions, and `private(set)` / `fileprivate(set)` properties. Function
/// bodies, local `let`/`var` bindings, and `private` / `fileprivate`
/// declarations are skipped.
pub(super) fn extract_ast_declarations(root: Node<'_>, source: &str) -> DeclarationRecords {
    let mut items = Vec::new();
    // Extensions can precede their type. Only declarations restrict the
    // type itself, so a private extension never hides a visible type.
    let mut cursor = root.walk();
    let hidden: FxHashSet<_> = root
        .named_children(&mut cursor)
        .filter(|node| {
            matches!(
                node.kind(),
                "class_declaration" | "protocol_declaration" | "typealias_declaration"
            )
        })
        .filter(|node| !is_extension(*node) && !is_visible(*node, source, true))
        .filter_map(|node| type_decl_name(node, source).map(|(name, _)| name))
        .collect();
    let visible = root.named_children(&mut cursor).filter(|node| {
        !is_extension(*node)
            || !type_decl_name(*node, source).is_some_and(|(name, _)| hidden.contains(&name))
    });
    walk_declarations(visible, source, true, &mut items);
    declaration_records(source, items)
}

fn is_extension(node: Node<'_>) -> bool {
    node.child_by_field_name("declaration_kind")
        .is_some_and(|kind| kind.kind() == "extension")
}

fn walk_declarations<'a>(
    nodes: impl Iterator<Item = Node<'a>>,
    source: &str,
    default_visible: bool,
    items: &mut Vec<(String, usize, &'static str)>,
) {
    for node in nodes {
        match node.kind() {
            "class_declaration" => visit_class_or_extension(node, source, default_visible, items),
            "protocol_declaration" => visit_protocol(node, source, default_visible, items),
            "typealias_declaration" if is_visible(node, source, default_visible) => {
                if let Some((name, start)) = type_decl_name(node, source) {
                    items.push((name, start, "type"));
                }
            }
            "macro_declaration" if is_visible(node, source, default_visible) => {
                let mut mc = node.walk();
                if let Some(name_node) = node
                    .named_children(&mut mc)
                    .find(|child| child.kind() == "simple_identifier")
                {
                    push_ident(name_node, source, "macro", items);
                };
            }
            "function_declaration" | "protocol_function_declaration"
                if is_visible(node, source, default_visible) =>
            {
                if let Some(name_node) = node.child_by_field_name("name") {
                    push_ident(name_node, source, "function", items);
                }
            }
            "property_declaration" | "protocol_property_declaration"
                if is_visible(node, source, default_visible) =>
            {
                visit_property(node, source, items);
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
        _ => "type",
    };
    if visible {
        if let Some((name, start)) = type_decl_name(node, source) {
            items.push((name, start, kind));
        }
    }
    if let Some(body) = node.child_by_field_name("body") {
        let member_default = if is_ext { visible } else { true };
        walk_declarations(
            body.named_children(&mut body.walk()),
            source,
            member_default,
            items,
        );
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
        walk_declarations(body.named_children(&mut body.walk()), source, true, items);
    }
}

fn visit_property(node: Node<'_>, source: &str, items: &mut Vec<(String, usize, &'static str)>) {
    let kind = property_kind(node);
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "pattern" {
            collect_pattern_idents(child, source, kind, items);
        }
    }
}

fn direct_child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == kind);
    found
}

fn property_kind(node: Node<'_>) -> &'static str {
    let binding = direct_child(node, "value_binding_pattern").or_else(|| {
        node.child_by_field_name("name")
            .and_then(|pat| direct_child(pat, "value_binding_pattern"))
    });
    match binding.and_then(|b| b.child_by_field_name("mutability")) {
        Some(m) if m.kind() == "let" => "let",
        _ => "var",
    }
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
        "simple_identifier" => push_ident(node, source, kind, items),
        _ => {}
    }
}

include!("extract_ast_helpers.rs");
