use super::types::RustUseBinding;
use tree_sitter::Node;

pub(super) fn collect_use_declaration(
    node: Node<'_>,
    source: &str,
    mod_path: &[String],
    block_id: usize,
    out: &mut Vec<RustUseBinding>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "visibility_modifier" || child.kind() == "attribute_item" {
            continue;
        }
        collect_use_tree(child, source, mod_path, block_id, &[], false, out);
    }
}

pub(super) fn collect_extern_crate(
    node: Node<'_>,
    source: &str,
    mod_path: &[String],
    block_id: usize,
    out: &mut Vec<RustUseBinding>,
) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let crate_name = clean_ident(&source[name_node.byte_range()]);
    if crate_name.is_empty() {
        return;
    }
    let alias = node
        .child_by_field_name("alias")
        .map(|n| clean_ident(&source[n.byte_range()]))
        .filter(|s| !s.is_empty() && s != "_")
        .unwrap_or_else(|| crate_name.clone());
    out.push(RustUseBinding {
        mod_path: mod_path.to_vec(),
        block_id,
        alias,
        segments: vec![crate_name],
        absolute: true,
        is_glob: false,
    });
}

fn collect_use_tree(
    node: Node<'_>,
    source: &str,
    mod_path: &[String],
    block_id: usize,
    prefix: &[String],
    absolute: bool,
    out: &mut Vec<RustUseBinding>,
) {
    match node.kind() {
        "use_as_clause" => {
            let Some(path_node) = node.child_by_field_name("path") else {
                return;
            };
            let Some(alias_node) = node.child_by_field_name("alias") else {
                return;
            };
            let alias = clean_ident(&source[alias_node.byte_range()]);
            if alias.is_empty() || alias == "_" {
                return;
            }
            let (mut segs, abs) = extract_path_segments(path_node, source);
            let mut full = prefix.to_vec();
            full.append(&mut segs);
            out.push(RustUseBinding {
                mod_path: mod_path.to_vec(),
                block_id,
                alias,
                segments: full,
                absolute: absolute || abs,
                is_glob: false,
            });
        }
        "scoped_use_list" => {
            let mut full = prefix.to_vec();
            let mut abs = absolute;
            if let Some(path_node) = node.child_by_field_name("path") {
                let (mut segs, is_abs) = extract_path_segments(path_node, source);
                abs |= is_abs;
                full.append(&mut segs);
            }
            if let Some(list) = node.child_by_field_name("list") {
                let mut cursor = list.walk();
                for child in list.named_children(&mut cursor) {
                    collect_use_tree(child, source, mod_path, block_id, &full, abs, out);
                }
            }
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_use_tree(child, source, mod_path, block_id, prefix, absolute, out);
            }
        }
        "use_wildcard" => {
            let mut full = prefix.to_vec();
            let mut abs = absolute;
            let mut cursor = node.walk();
            if let Some(path_node) = node.named_children(&mut cursor).next() {
                let (mut segs, is_abs) = extract_path_segments(path_node, source);
                abs |= is_abs;
                full.append(&mut segs);
            }
            out.push(RustUseBinding {
                mod_path: mod_path.to_vec(),
                block_id,
                alias: "*".to_string(),
                segments: full,
                absolute: abs,
                is_glob: true,
            });
        }
        "scoped_identifier" | "identifier" | "self" | "crate" | "super" => {
            let (mut segs, abs) = extract_path_segments(node, source);
            let mut full = prefix.to_vec();
            if segs.as_slice() == ["self"] {
                if let Some(alias) = full.last().cloned() {
                    out.push(RustUseBinding {
                        mod_path: mod_path.to_vec(),
                        block_id,
                        alias,
                        segments: full,
                        absolute: absolute || abs,
                        is_glob: false,
                    });
                }
                return;
            }
            full.append(&mut segs);
            if let Some(alias) = full.last().cloned() {
                out.push(RustUseBinding {
                    mod_path: mod_path.to_vec(),
                    block_id,
                    alias,
                    segments: full,
                    absolute: absolute || abs,
                    is_glob: false,
                });
            }
        }
        _ => {}
    }
}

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
