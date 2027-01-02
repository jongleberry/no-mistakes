use super::extract_ast::{member_visibility, unconditional_private_types};
use crate::codebase::swift::exports::scope::{collect_binders, is_label, is_scope, Scope};
use crate::codebase::swift::exports::SwiftVis;
use tree_sitter::Node;

mod properties;
use properties::{collect_properties, has_static_modifier, is_extension};

// An extension already references its nominal type. Preserve that owner
// when recording implicit self reads so unrelated properties do not match.
pub(super) fn collect(root: Node<'_>, source: &str, file: &mut super::SwiftFileFacts) {
    let hidden = unconditional_private_types(root, source);
    let mut reads = Vec::new();
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        if !matches!(node.kind(), "class_declaration" | "protocol_declaration") {
            continue;
        }
        let (Some(name), Some(body)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("body"),
        ) else {
            continue;
        };
        let owner = source[name.byte_range()].trim_matches('`');
        let is_ext = is_extension(node);
        if is_ext && hidden.contains(owner) {
            continue;
        }
        let Some(vis) = member_visibility(node, source, SwiftVis::Internal) else {
            if is_ext {
                collect_extension_reads(owner, body, source, &mut reads);
            }
            continue;
        };
        collect_properties(body, owner, vis, is_ext, source, file);
        if is_ext {
            collect_extension_reads(owner, body, source, &mut reads);
        }
    }
    file.extension_reads = reads;
}

fn collect_extension_reads(
    owner: &str,
    body: Node<'_>,
    source: &str,
    reads: &mut Vec<(String, Vec<(String, bool)>)>,
) {
    let mut names = Vec::new();
    let mut scopes = Vec::new();
    let mut cursor = body.walk();
    for member in body.named_children(&mut cursor) {
        let is_static = has_static_modifier(member, source);
        walk_reads(member, source, is_static, &mut scopes, &mut names);
    }
    names.sort_unstable();
    names.dedup();
    reads.push((owner.to_owned(), names));
}

fn walk_reads(
    node: Node<'_>,
    source: &str,
    in_static: bool,
    scopes: &mut Vec<Scope>,
    names: &mut Vec<(String, bool)>,
) {
    if matches!(
        node.kind(),
        "navigation_suffix"
            | "value_argument_label"
            | "class_declaration"
            | "protocol_declaration"
            | "type_identifier"
            | "user_type"
            | "import_declaration"
            | "attribute"
    ) {
        return;
    }
    let opens_scope = is_scope(node.kind());
    if opens_scope {
        scopes.push(collect_binders(node, source));
    }
    if node.kind() == "simple_identifier" {
        let raw = source[node.byte_range()].trim_matches('`');
        if raw != "_"
            && !raw.starts_with(char::is_uppercase)
            && !is_label(node)
            && !is_tuple_label(node)
            && !scopes
                .iter()
                .any(|scope| scope.defines(node) || scope.hides(raw, node.start_byte()))
        {
            names.push((raw.to_owned(), in_static));
        }
    } else if node.named_child_count() != 0 {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            walk_reads(child, source, in_static, scopes, names);
        }
    }
    if opens_scope {
        scopes.pop();
    }
}

fn is_tuple_label(node: Node<'_>) -> bool {
    node.parent()
        .is_some_and(|p| p.kind() == "tuple_expression")
        && node.next_sibling().is_some_and(|s| s.kind() == ":")
}
