use tree_sitter::Node;

pub(super) fn extract_path_segments(node: Node<'_>, source: &str) -> (Vec<String>, bool) {
    let raw = source[node.byte_range()].trim();
    let absolute = raw.starts_with("::");
    let mut segments = Vec::new();
    let mut unrepresentable = false;
    collect_path_parts(node, source, &mut segments, &mut unrepresentable);
    if unrepresentable {
        segments.clear();
    }
    (segments, absolute)
}

fn collect_path_parts(
    node: Node<'_>,
    source: &str,
    out: &mut Vec<String>,
    unrepresentable: &mut bool,
) {
    match node.kind() {
        "scoped_identifier" | "scoped_type_identifier" => {
            if let Some(path) = node.child_by_field_name("path") {
                collect_path_parts(path, source, out, unrepresentable);
            }
            if let Some(name) = node.child_by_field_name("name") {
                collect_path_parts(name, source, out, unrepresentable);
            }
        }
        "generic_function" => {
            if let Some(func) = node.child_by_field_name("function") {
                collect_path_parts(func, source, out, unrepresentable);
            }
        }
        "generic_type" => {
            if let Some(ty) = node.child_by_field_name("type") {
                collect_path_parts(ty, source, out, unrepresentable);
            }
        }
        // A `<T as Trait>::item` qualifier cannot be represented as plain
        // segments; treating the tail as a bare path would invent a target.
        "bracketed_type" | "qualified_type" => {
            *unrepresentable = true;
        }
        "identifier" | "type_identifier" | "self" | "crate" | "super" | "metavariable" => {
            let text = clean_ident(&source[node.byte_range()]);
            if !text.is_empty() {
                out.push(text);
            }
        }
        _ => {}
    }
}

pub(super) fn clean_ident(raw: &str) -> String {
    raw.trim().trim_start_matches("r#").to_string()
}

use super::types::RustVisibility;

pub(super) fn parse_visibility_modifier(node: Node<'_>, source: &str) -> RustVisibility {
    let mut cursor = node.walk();
    let Some(modifier) = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "visibility_modifier")
    else {
        return RustVisibility::Private;
    };
    let text = source[modifier.byte_range()].trim().replace(' ', "");
    match text.as_str() {
        "pub" => RustVisibility::Public,
        "pub(crate)" => RustVisibility::Crate,
        "pub(super)" => RustVisibility::Super,
        "pub(self)" => RustVisibility::Private,
        _ => RustVisibility::Restricted,
    }
}
