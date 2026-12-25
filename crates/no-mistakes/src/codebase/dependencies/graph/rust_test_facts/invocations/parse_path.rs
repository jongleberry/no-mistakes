use super::types::RustVisibility;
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

pub(super) fn parse_visibility_modifier(node: Node<'_>, source: &str) -> RustVisibility {
    let mut cursor = node.walk();
    let Some(modifier) = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "visibility_modifier")
    else {
        return RustVisibility::Private;
    };
    let text = source[modifier.byte_range()].trim();
    if text == "pub" {
        return RustVisibility::Public;
    }
    let Some(scope) = text
        .strip_prefix("pub")
        .and_then(|rest| rest.trim().strip_prefix('('))
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return RustVisibility::Unreadable;
    };
    let scope = scope.trim();
    let path = scope
        .strip_prefix("in")
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map_or(scope, str::trim);
    let segments: Vec<String> = path.split("::").map(clean_ident).collect();
    match segments.as_slice() {
        [only] if only == "crate" => RustVisibility::Crate,
        [only] if only == "super" => RustVisibility::Super,
        [only] if only == "self" => RustVisibility::Private,
        _ => RustVisibility::In(segments),
    }
}
