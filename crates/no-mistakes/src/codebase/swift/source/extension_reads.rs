use tree_sitter::Node;

// An extension already references its nominal type. Preserve that owner
// when recording implicit self reads so unrelated properties do not match.
pub(super) fn collect(root: Node<'_>, source: &str, file: &mut super::SwiftFileFacts) {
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
        file.type_bodies.push((
            owner.to_owned(),
            body.start_position().row as u32 + 1..=body.end_position().row as u32 + 1,
        ));
        if !node
            .child_by_field_name("declaration_kind")
            .is_some_and(|kind| kind.kind() == "extension")
        {
            continue;
        }
        let mut names = Vec::new();
        let mut stack = vec![body];
        while let Some(current) = stack.pop() {
            if matches!(
                current.kind(),
                "navigation_suffix" | "value_argument_label" | "class_declaration" | "pattern"
            ) {
                continue;
            }
            if current.kind() == "simple_identifier" {
                let raw = source[current.byte_range()].trim_matches('`');
                if raw.starts_with(char::is_lowercase) {
                    names.push(raw.to_owned());
                }
            } else if current.named_child_count() != 0 {
                let mut cursor = current.walk();
                stack.extend(current.named_children(&mut cursor));
            }
        }
        names.sort_unstable();
        names.dedup();
        reads.push((owner.to_owned(), names));
    }
    file.extension_reads = reads;
}
