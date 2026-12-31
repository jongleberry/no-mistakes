use super::{has_modifier, is_accessible, Node, Range};

// The outer type name remains both a declaration and a reference in every
// partial part. Those edges cover private members without publishing their
// names. Keep walking hidden bodies for references to other files.
pub(super) fn private_nested(node: Node<'_>, source: &str) -> bool {
    matches!(
        node.kind(),
        "class_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "delegate_declaration"
    ) && node
        .parent()
        .and_then(|list| list.parent())
        .is_some_and(|owner| {
            matches!(
                owner.kind(),
                "class_declaration"
                    | "struct_declaration"
                    | "record_declaration"
                    | "interface_declaration"
            )
        })
        && !is_accessible(node, source)
        // Another part may supply public or internal accessibility.
        && (!has_modifier(node, source, "partial") || has_modifier(node, source, "private"))
}

pub(super) fn has_token(node: Node<'_>, expected: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|child| child.kind() == expected);
    found
}

pub(super) fn mask_ranges_in_source(source: &str, ranges: &[Range<usize>]) -> String {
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
