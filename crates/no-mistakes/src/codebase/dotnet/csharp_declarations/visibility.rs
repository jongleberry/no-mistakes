use std::ops::Range;
use tree_sitter::Node;

// The outer type name remains both a declaration and a reference in every
// partial part. Those edges cover private members without publishing their
// names. Keep walking hidden bodies for references to other files.
pub(super) fn private_owner(node: Node<'_>, source: &str) -> Option<usize> {
    let owner = node.parent()?.parent()?;
    // Another part can supply the access modifier of a partial declaration.
    (matches!(
        owner.kind(),
        "class_declaration" | "struct_declaration" | "record_declaration" | "interface_declaration"
    ) && !is_accessible(node, source)
        && (!has_modifier(node, source, "partial") || has_modifier(node, source, "private")))
    .then_some(owner.start_byte())
}

pub(super) fn has_token(node: Node<'_>, expected: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|child| child.kind() == expected);
    found
}

pub(in super::super) fn mask_ranges_in_source(source: String, ranges: &[Range<usize>]) -> String {
    let mut masked = source.into_bytes();
    for range in ranges {
        for byte in &mut masked[range.clone()] {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(masked).expect("masking replaces UTF-8 identifier ranges with ASCII spaces")
}

pub(in super::super) fn enclosing_type_name(mut node: Node<'_>, source: &str) -> Option<String> {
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

pub(super) fn is_accessible(node: Node<'_>, source: &str) -> bool {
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

pub(super) fn has_modifier(node: Node<'_>, source: &str, expected: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| child.kind() == "modifier" && &source[child.byte_range()] == expected);
    found
}

// Selected members, qualified types and attributes also occupy a name field.
fn possible_use(node: Node<'_>) -> bool {
    node.kind() == "identifier"
        && node.parent().is_some_and(|parent| {
            parent.child_by_field_name("name") != Some(node)
                || matches!(
                    parent.kind(),
                    "member_access_expression"
                        | "member_binding_expression"
                        | "qualified_name"
                        | "attribute"
                        | "alias_qualified_name"
                )
        })
}

#[derive(Default)]
pub(super) struct LocalUses<'a> {
    names: crate::fx::FxHashSet<&'a str>,
    attributes: crate::fx::FxHashSet<&'a str>,
}

impl<'a> LocalUses<'a> {
    pub(super) fn record(&mut self, node: Node<'_>, source: &'a str) {
        if possible_use(node) {
            self.names
                .insert(source[node.byte_range()].trim_start_matches('@'));
        } else if node.kind() == "attribute" {
            if let Some(name) = attribute_identifier(node) {
                self.attributes
                    .insert(source[name.byte_range()].trim_start_matches('@'));
            }
        }
    }
}

// Only the selected attribute name gets suffix lookup. The regular walk
// still records its written spelling, qualifiers and argument expressions.
fn attribute_identifier(node: Node<'_>) -> Option<Node<'_>> {
    let mut name = node.child_by_field_name("name")?;
    if matches!(name.kind(), "qualified_name" | "alias_qualified_name") {
        name = name.child_by_field_name("name")?;
    }
    if name.kind() == "generic_name" {
        name = name.named_child(0)?;
    }
    (name.kind() == "identifier").then_some(name)
}

impl super::Visibility {
    pub(super) fn retain_local_uses(
        &mut self,
        records: &super::DeclarationRecords,
        uses: &LocalUses<'_>,
    ) {
        self.local_uses.extend(
            records
                .keys()
                .filter(|(name, kind)| {
                    uses.names.contains(name.as_str())
                        || (*kind == "class"
                            && name
                                .strip_suffix("Attribute")
                                .is_some_and(|short| uses.attributes.contains(short)))
                })
                .map(|(name, _)| name)
                .cloned(),
        );
    }
}
