use crate::codebase::lang_frontends::declaration_lines::DeclarationRecords;
use std::collections::{BTreeMap, BTreeSet};
mod visibility;
use std::ops::Range;
use tree_sitter::{Node, Tree};
use visibility::{has_token, mask_ranges_in_source};

pub(super) struct CSharpDeclarations {
    pub has_extension: bool,
    pub records: DeclarationRecords,
    pub member_owners: BTreeMap<String, BTreeSet<String>>,
    pub masked_source: String,
}

pub(super) fn parse_csharp_tree(source: &str) -> Tree {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    parser
        .parse(source, None)
        .expect("tree-sitter-c-sharp produces a syntax tree")
}

#[derive(Default)]
struct DeclSink {
    records: DeclarationRecords,
    member_owners: BTreeMap<String, BTreeSet<String>>,
    mask_ranges: Vec<Range<usize>>,
}

pub(super) fn extract_csharp_declarations(tree: &Tree, source: &str) -> CSharpDeclarations {
    let mut sink = DeclSink::default();
    let mut has_extension = false;
    let mut stack = vec![(tree.root_node(), false)];

    while let Some((node, hidden)) = stack.pop() {
        if !has_extension
            && matches!(
                node.kind(),
                "method_declaration" | "constructor_declaration" | "local_function_statement"
            )
        {
            has_extension = super::csharp_invocations::MethodShape::parse(node, source).extension;
        }
        let hidden = hidden || visibility::private_nested(node, source);
        if matches!(
            node.kind(),
            "namespace_declaration" | "file_scoped_namespace_declaration"
        ) {
            if let Some(name) = node.child_by_field_name("name") {
                sink.mask_ranges.push(name.byte_range());
            }
        }
        if let Some((kind, priority, mask)) = classify_declaration(node, source) {
            if !hidden {
                record_named(node, source, kind, priority, mask, &mut sink);
            } else if let Some(name) = node.child_by_field_name("name") {
                sink.mask_ranges.push(name.byte_range());
            }
        } else if !hidden
            && node.kind() == "field_declaration"
            && is_accessible(node, source)
            && has_modifier(node, source, "const")
        {
            collect_const_declarators(node, source, &mut sink);
        }

        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push((child, hidden));
        }
    }

    let masked_source = mask_ranges_in_source(source, &sink.mask_ranges);
    CSharpDeclarations {
        has_extension,
        records: sink.records,
        member_owners: sink.member_owners,
        masked_source,
    }
}

fn classify_declaration(node: Node<'_>, source: &str) -> Option<(&'static str, u8, bool)> {
    match node.kind() {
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

fn record_named(
    node: Node<'_>,
    source: &str,
    kind: &'static str,
    priority: u8,
    mask: bool,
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
    sink.records
        .entry((name.to_string(), kind))
        .and_modify(|old| *old = (*old).min(line))
        .or_insert(line);
    if priority == 1 {
        if let Some(owner) = enclosing_type_name(node, source) {
            sink.member_owners
                .entry(name.to_string())
                .or_default()
                .insert(owner);
        }
    }
    if mask {
        sink.mask_ranges.push(range);
    }
}

pub(super) fn enclosing_type_name(mut node: Node<'_>, source: &str) -> Option<String> {
    while let Some(parent) = node.parent() {
        if matches!(
            parent.kind(),
            "class_declaration"
                | "struct_declaration"
                | "interface_declaration"
                | "record_declaration"
        ) {
            let name_node = parent.child_by_field_name("name")?;
            let name = source[name_node.byte_range()]
                .strip_prefix('@')
                .unwrap_or(&source[name_node.byte_range()]);
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
        node = parent;
    }
    None
}

fn collect_const_declarators(field_node: Node<'_>, source: &str, sink: &mut DeclSink) {
    let mut cursor = field_node.walk();
    for child in field_node.named_children(&mut cursor) {
        if child.kind() != "variable_declaration" {
            continue;
        }
        let mut decl_cursor = child.walk();
        for decl in child.named_children(&mut decl_cursor) {
            if decl.kind() == "variable_declarator" {
                record_named(decl, source, "const", 1, true, sink);
            }
        }
    }
}

fn is_accessible(node: Node<'_>, source: &str) -> bool {
    if node
        .parent()
        .and_then(|body| body.parent())
        .is_some_and(|owner| owner.kind() == "interface_declaration")
    {
        return !has_modifier(node, source, "private");
    }
    ["public", "internal", "protected"]
        .iter()
        .any(|modifier| has_modifier(node, source, modifier))
}

fn has_modifier(node: Node<'_>, source: &str, expected: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| child.kind() == "modifier" && &source[child.byte_range()] == expected);
    found
}
