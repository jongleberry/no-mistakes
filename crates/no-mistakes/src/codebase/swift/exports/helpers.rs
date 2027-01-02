use super::{SwiftExportFacts, SwiftImport, SwiftVis};
use tree_sitter::Node;

pub(super) fn record_import(node: Node<'_>, src: &str, out: &mut SwiftExportFacts) {
    let raw = text(node, src);
    let testable = raw.contains("@testable");
    let exported = raw.contains("@_exported");
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "identifier" {
            let module = text(child, src).split('.').next().unwrap_or("").trim();
            if !module.is_empty() {
                out.imports.push(SwiftImport {
                    module: module.to_owned(),
                    testable,
                    exported,
                });
            }
        }
    }
}

pub(super) fn is_extension(node: Node<'_>, src: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|c| text(c, src) == "extension");
    found
}

pub(super) fn decl_name(node: Node<'_>, src: &str) -> Option<(String, usize, usize)> {
    let name_node = node.child_by_field_name("name")?;
    let name = text(name_node, src).trim().trim_matches('`').to_owned();
    (!name.is_empty()).then_some((name, name_node.id(), name_node.start_position().row + 1))
}

pub(super) fn property_name(node: Node<'_>, src: &str) -> Option<(String, usize, usize)> {
    pattern_name(node.child_by_field_name("name")?, src)
}

pub(super) fn pattern_name(pat: Node<'_>, src: &str) -> Option<(String, usize, usize)> {
    let mut stack = vec![pat];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "simple_identifier" {
            let name = text(cur, src).trim().trim_matches('`').to_owned();
            if !name.is_empty() {
                return Some((name, cur.id(), cur.start_position().row + 1));
            }
        }
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
    }
    None
}

pub(super) fn record_typealias_target(
    node: Node<'_>,
    src: &str,
    out: &mut SwiftExportFacts,
) -> Option<String> {
    let val = node.child_by_field_name("value")?;
    let raw = text(val, src).trim();
    let base = raw.split('<').next().unwrap_or(raw).trim();
    if base.is_empty() || !base.split('.').all(is_ident) {
        return None;
    }
    // Alias resolution owns cross-file references. Keep local evidence for the
    // complete target, including generic arguments, without adding bare refs.
    let mut pending = vec![val];
    while let Some(part) = pending.pop() {
        out.record_possible_use(part, src);
        pending.extend(part.named_children(&mut part.walk()));
    }
    Some(base.to_owned())
}

pub(super) fn extract_vis(node: Node<'_>, src: &str) -> Option<SwiftVis> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "modifiers" {
            continue;
        }
        let mut mc = child.walk();
        for m in child.named_children(&mut mc) {
            if m.kind() == "visibility_modifier" {
                let raw = text(m, src).trim();
                if raw.starts_with("private") || raw.starts_with("fileprivate") {
                    return None;
                }
                if raw.starts_with("public") || raw.starts_with("open") {
                    return Some(SwiftVis::Public);
                }
                if raw.starts_with("package") {
                    return Some(SwiftVis::Package);
                }
                return Some(SwiftVis::Internal);
            }
        }
    }
    Some(SwiftVis::Internal)
}

pub(super) fn is_entrypoint(node: Node<'_>, src: &str) -> bool {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "modifiers" {
            continue;
        }
        let raw = text(child, src);
        if raw.contains("@main") || raw.contains("@objc") || raw.contains("@_cdecl") {
            return true;
        }
    }
    false
}

pub(super) fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// `Module.Member` counts for that module only, so its member identifier is not also a bare use.
pub(super) fn mark_qualified_member(
    node: Node<'_>,
    src: &str,
    lhs: &str,
    member: &str,
    out: &mut SwiftExportFacts,
) {
    let mut leaves = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if matches!(cur.kind(), "simple_identifier" | "type_identifier") {
            leaves.push(cur);
            continue;
        }
        let start = stack.len();
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
        stack[start..].reverse();
    }
    if let [first, second, ..] = leaves.as_slice() {
        if text(*first, src) == lhs && text(*second, src) == member {
            out.qualified_members.insert(second.id());
        }
    }
}

pub(super) fn text<'a>(node: Node<'_>, src: &'a str) -> &'a str {
    &src[node.byte_range()]
}
