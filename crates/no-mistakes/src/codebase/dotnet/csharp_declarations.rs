use crate::codebase::lang_frontends::declaration_lines::DeclarationRecords;
use std::collections::{BTreeMap, BTreeSet};
mod fields;
mod scopes;
mod visibility;
pub(in crate::codebase::dotnet) use fields::type_identity;
pub(crate) use fields::{MemberOwner, PartialField, PartialRead};
pub(crate) use scopes::Visibility;
use std::ops::Range;
use tree_sitter::{Node, Tree};
pub(super) use visibility::enclosing_type_name;
pub(super) use visibility::mask_ranges_in_source;
use visibility::{has_modifier, has_token, is_accessible};

pub(super) struct CSharpDeclarations {
    pub visibility: Visibility,
    pub has_extension: bool,
    pub records: DeclarationRecords,
    pub member_owners: BTreeMap<String, BTreeSet<String>>,
    pub mask_ranges: Vec<Range<usize>>,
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
    visibility: Visibility,
    records: DeclarationRecords,
    member_owners: BTreeMap<String, BTreeSet<String>>,
    mask_ranges: Vec<Range<usize>>,
}

pub(super) fn extract_csharp_declarations(tree: &Tree, source: &str) -> CSharpDeclarations {
    let mut uses = visibility::LocalUses::default();
    let mut sink = DeclSink::default();
    let mut has_extension = false;
    let mut stack = vec![(tree.root_node(), None)];

    while let Some((node, mut hidden)) = stack.pop() {
        let syntax = node.kind();
        uses.record(node, source);
        if !has_extension
            && matches!(
                syntax,
                "method_declaration" | "constructor_declaration" | "local_function_statement"
            )
        {
            has_extension = super::csharp_invocations::MethodShape::parse(node, source).extension;
        }
        if matches!(
            syntax,
            "namespace_declaration" | "file_scoped_namespace_declaration"
        ) {
            if let Some(name) = node.child_by_field_name("name") {
                sink.mask_ranges.push(name.byte_range());
            }
        }
        if let Some((kind, priority, mask)) = classify_declaration(syntax, node, source) {
            if priority == 0 {
                hidden = hidden.or_else(|| visibility::private_owner(node, source));
            }
            record_named(node, source, kind, priority, mask, hidden, &mut sink);
        } else if syntax == "field_declaration"
            && is_accessible(node, source)
            && has_modifier(node, source, "const")
        {
            collect_const_declarators(node, source, hidden, &mut sink);
        }

        if node.named_child_count() != 0 {
            let mut cursor = node.walk();
            stack.extend(
                node.named_children(&mut cursor)
                    .map(|child| (child, hidden)),
            );
        }
    }

    sink.visibility.retain_local_uses(&sink.records, &uses);
    CSharpDeclarations {
        has_extension,
        visibility: sink.visibility,
        records: sink.records,
        member_owners: sink.member_owners,
        mask_ranges: sink.mask_ranges,
    }
}

fn classify_declaration(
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

pub(super) fn is_type_kind(kind: &str) -> bool {
    matches!(kind, "class" | "struct" | "interface" | "enum" | "delegate")
}

fn record_named(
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
        sink.visibility.part(node, source);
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
        sink.visibility
            .record_member_owner(node, name, hidden, source);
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

fn collect_const_declarators(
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
