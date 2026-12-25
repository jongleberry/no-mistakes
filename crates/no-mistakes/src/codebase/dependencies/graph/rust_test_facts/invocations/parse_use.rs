use super::parse_path::{clean_ident, extract_path_segments, parse_visibility_modifier};
use super::types::{RustUseBinding, RustVisibility};
use tree_sitter::Node;

pub(super) fn collect_use_declaration(
    node: Node<'_>,
    source: &str,
    mod_path: &[String],
    block_id: usize,
    out: &mut Vec<RustUseBinding>,
) {
    let visibility = parse_visibility_modifier(node, source);
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "visibility_modifier" || child.kind() == "attribute_item" {
            continue;
        }
        collect_use_tree(
            child,
            &[],
            false,
            &mut UseTreeCtx {
                source,
                mod_path,
                block_id,
                visibility: visibility.clone(),
                out,
            },
        );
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
        visibility: parse_visibility_modifier(node, source),
    });
}

fn use_path_segments(prefix: &[String], mut segs: Vec<String>) -> Vec<String> {
    if segs.len() > 1 && segs.last().map(String::as_str) == Some("self") {
        segs.pop();
    }
    let mut full = prefix.to_vec();
    if segs.as_slice() != ["self"] || prefix.is_empty() {
        full.append(&mut segs);
    }
    full
}

struct UseTreeCtx<'a> {
    source: &'a str,
    mod_path: &'a [String],
    block_id: usize,
    visibility: RustVisibility,
    out: &'a mut Vec<RustUseBinding>,
}

fn collect_use_tree(node: Node<'_>, prefix: &[String], absolute: bool, ctx: &mut UseTreeCtx<'_>) {
    let source = ctx.source;
    let mod_path = ctx.mod_path;
    let block_id = ctx.block_id;
    let visibility = ctx.visibility.clone();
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
            let (segs, abs) = extract_path_segments(path_node, source);
            let full = use_path_segments(prefix, segs);
            ctx.out.push(RustUseBinding {
                mod_path: mod_path.to_vec(),
                block_id,
                alias,
                segments: full,
                absolute: absolute || abs,
                is_glob: false,
                visibility,
            });
        }
        "scoped_use_list" => {
            let mut full = prefix.to_vec();
            let mut abs = absolute;
            if let Some(path_node) = node.child_by_field_name("path") {
                let (segs, is_abs) = extract_path_segments(path_node, source);
                abs |= is_abs;
                full.extend(use_path_segments(&[], segs));
            }
            if let Some(list) = node.child_by_field_name("list") {
                let mut cursor = list.walk();
                for child in list.named_children(&mut cursor) {
                    collect_use_tree(child, &full, abs, ctx);
                }
            }
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_use_tree(child, prefix, absolute, ctx);
            }
        }
        "use_wildcard" => {
            let mut full = prefix.to_vec();
            let mut abs = absolute;
            let mut cursor = node.walk();
            if let Some(path_node) = node.named_children(&mut cursor).next() {
                let (segs, is_abs) = extract_path_segments(path_node, source);
                abs |= is_abs;
                full.extend(use_path_segments(&[], segs));
            }
            ctx.out.push(RustUseBinding {
                mod_path: mod_path.to_vec(),
                block_id,
                alias: "*".to_string(),
                segments: full,
                absolute: abs,
                is_glob: true,
                visibility,
            });
        }
        "scoped_identifier" | "identifier" | "self" | "crate" | "super" => {
            let (segs, abs) = extract_path_segments(node, source);
            let full = use_path_segments(prefix, segs);
            if let Some(alias) = full.last().cloned() {
                ctx.out.push(RustUseBinding {
                    mod_path: mod_path.to_vec(),
                    block_id,
                    alias,
                    segments: full,
                    absolute: absolute || abs,
                    is_glob: false,
                    visibility,
                });
            }
        }
        _ => {}
    }
}
