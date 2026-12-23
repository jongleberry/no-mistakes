use tree_sitter::Node;

pub(super) fn extract_path_segments(node: Node<'_>, source: &str) -> (Vec<String>, bool) {
    let raw = source[node.byte_range()].trim();
    let absolute = raw.starts_with("::");
    let mut segments = Vec::new();
    collect_path_parts(node, source, &mut segments);
    (segments, absolute)
}

fn collect_path_parts(node: Node<'_>, source: &str, out: &mut Vec<String>) {
    match node.kind() {
        "scoped_identifier" | "scoped_type_identifier" => {
            if let Some(path) = node.child_by_field_name("path") {
                collect_path_parts(path, source, out);
            }
            if let Some(name) = node.child_by_field_name("name") {
                collect_path_parts(name, source, out);
            }
        }
        "generic_function" => {
            if let Some(func) = node.child_by_field_name("function") {
                collect_path_parts(func, source, out);
            }
        }
        "generic_type" => {
            if let Some(ty) = node.child_by_field_name("type") {
                collect_path_parts(ty, source, out);
            }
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
