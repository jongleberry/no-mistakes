use crate::codebase::lang_frontends::declaration_lines::DeclarationRecords;
use std::collections::BTreeMap;
use std::ops::Range;
use tree_sitter::{Node, Tree};

pub(super) struct CSharpDeclarations {
    pub records: DeclarationRecords,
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

pub(super) fn extract_csharp_declarations(tree: &Tree, source: &str) -> CSharpDeclarations {
    let mut records: BTreeMap<String, (u8, u32, &'static str)> = BTreeMap::new();
    let mut mask_ranges: Vec<Range<usize>> = Vec::new();
    let mut stack = vec![tree.root_node()];

    while let Some(node) = stack.pop() {
        if let Some((kind, priority, mask)) = classify_declaration(node, source) {
            record_named(
                node,
                source,
                kind,
                priority,
                mask,
                &mut records,
                &mut mask_ranges,
            );
        } else if node.kind() == "field_declaration"
            && is_accessible(node, source)
            && has_modifier(node, source, "const")
        {
            collect_const_declarators(node, source, &mut records, &mut mask_ranges);
        }

        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }

    let records = records
        .into_iter()
        .map(|(name, (_, line, kind))| (name, (line, kind)))
        .collect();
    let masked_source = mask_ranges_in_source(source, &mask_ranges);
    CSharpDeclarations {
        records,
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
    records: &mut BTreeMap<String, (u8, u32, &'static str)>,
    mask_ranges: &mut Vec<Range<usize>>,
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
    records
        .entry(name.to_string())
        .and_modify(|(prev_prio, prev_line, prev_kind)| {
            if priority < *prev_prio || (priority == *prev_prio && line < *prev_line) {
                *prev_prio = priority;
                *prev_line = line;
                *prev_kind = kind;
            }
        })
        .or_insert((priority, line, kind));
    if mask {
        mask_ranges.push(range);
    }
}

fn collect_const_declarators(
    field_node: Node<'_>,
    source: &str,
    records: &mut BTreeMap<String, (u8, u32, &'static str)>,
    mask_ranges: &mut Vec<Range<usize>>,
) {
    let mut cursor = field_node.walk();
    for child in field_node.named_children(&mut cursor) {
        if child.kind() != "variable_declaration" {
            continue;
        }
        let mut decl_cursor = child.walk();
        for decl in child.named_children(&mut decl_cursor) {
            if decl.kind() == "variable_declarator" {
                record_named(decl, source, "const", 1, true, records, mask_ranges);
            }
        }
    }
}

fn is_accessible(node: Node<'_>, source: &str) -> bool {
    let mut cursor = node.walk();
    let found = node.named_children(&mut cursor).any(|child| {
        child.kind() == "modifier"
            && matches!(
                &source[child.byte_range()],
                "public" | "internal" | "protected"
            )
    });
    found
}

fn has_modifier(node: Node<'_>, source: &str, expected: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| child.kind() == "modifier" && &source[child.byte_range()] == expected);
    found
}

fn has_token(node: Node<'_>, expected: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|child| child.kind() == expected);
    found
}

fn mask_ranges_in_source(source: &str, ranges: &[Range<usize>]) -> String {
    let mut masked = source.as_bytes().to_vec();
    for range in ranges {
        for byte in &mut masked[range.clone()] {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(masked).expect("masking replaces UTF-8 identifier ranges with ASCII spaces")
}
