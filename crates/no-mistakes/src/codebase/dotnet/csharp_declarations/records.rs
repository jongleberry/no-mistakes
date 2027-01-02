use super::type_identity::type_declaration;
use super::visibility::{enclosing_type_name, has_modifier, has_token, is_accessible};
use super::{is_type_kind, DeclSink};
use tree_sitter::Node;

pub(super) fn classify_declaration(
    syntax: &str,
    node: Node<'_>,
    source: &str,
) -> Option<(&'static str, u8, bool)> {
    match syntax {
        "class_declaration" => Some(("class", 0, false)),
        "struct_declaration" => Some(("struct", 0, false)),
        "interface_declaration" => Some(("interface", 0, false)),
        "enum_declaration" => Some(("enum", 0, false)),
        "record_declaration" => {
            let kind = if has_token(node, "struct") {
                "struct"
            } else {
                "class"
            };
            Some((kind, 0, false))
        }
        "delegate_declaration" => Some(("delegate", 0, false)),
        "method_declaration" if is_accessible(node, source) => Some(("function", 1, true)),
        "property_declaration" if is_accessible(node, source) => Some(("property", 1, true)),
        _ => None,
    }
}

pub(super) fn record_named(
    node: Node<'_>,
    source: &str,
    kind: &'static str,
    priority: u8,
    mask: bool,
    hidden: Option<usize>,
    sink: &mut DeclSink,
) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let range = name_node.byte_range();
    let raw = &source[range.clone()];
    let name = raw.strip_prefix('@').unwrap_or(raw);
    if name.is_empty() {
        return;
    }
    let line = name_node.start_position().row as u32 + 1;
    let key = (name.to_string(), kind);
    if priority == 0 {
        sink.visibility.part(node, source, sink.type_model);
        if sink.type_model {
            if let Some(declaration) = type_declaration(node, source) {
                sink.type_declarations.push(declaration);
            }
        }
    }
    sink.visibility.record(
        name,
        priority == 0,
        hidden,
        hidden.is_some()
            && sink
                .records
                .range((name.to_owned(), "")..)
                .take_while(|((other, _), _)| other == name)
                .any(|((_, kind), _)| is_type_kind(kind) == (priority == 0)),
    );
    sink.records
        .entry(key)
        .and_modify(|old| *old = (*old).min(line))
        .or_insert(line);
    if priority == 1 {
        if has_modifier(node, source, "override") {
            sink.visibility.overrides.insert(name.to_owned());
        }
        if let Some(owner) = enclosing_type_name(node, source) {
            sink.member_owners
                .entry(name.to_string())
                .or_default()
                .insert(owner);
        }
    }
    if mask || hidden.is_some() {
        sink.mask_ranges.push(range);
    }
}

pub(super) fn collect_const_declarators(
    field_node: Node<'_>,
    source: &str,
    hidden: Option<usize>,
    sink: &mut DeclSink,
) {
    let mut cursor = field_node.walk();
    for child in field_node.named_children(&mut cursor) {
        if child.kind() != "variable_declaration" {
            continue;
        }
        let mut decl_cursor = child.walk();
        for decl in child.named_children(&mut decl_cursor) {
            if decl.kind() == "variable_declarator" {
                record_named(decl, source, "const", 1, true, hidden, sink);
            }
        }
    }
}
