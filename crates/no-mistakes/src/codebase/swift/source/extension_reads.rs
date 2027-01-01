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
        // Only direct properties belong to this owner. Nested declarations
        // have their own qualified owner, even on the same source line.
        collect_properties(body, owner, source, file);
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

fn collect_properties(body: Node<'_>, owner: &str, source: &str, file: &mut super::SwiftFileFacts) {
    let mut pending = vec![(body, owner.to_string())];
    while let Some((body, owner)) = pending.pop() {
        for child in body.named_children(&mut body.walk()) {
            match child.kind() {
                "property_declaration" | "protocol_property_declaration" => {
                    let mut items = Vec::new();
                    super::extract_ast::visit_property(child, source, &mut items);
                    file.property_owners
                        .extend(items.into_iter().map(|(name, _, _)| (owner.clone(), name)));
                }
                "class_declaration" | "protocol_declaration" => {
                    if let (Some(name), Some(nested)) = (
                        child.child_by_field_name("name"),
                        child.child_by_field_name("body"),
                    ) {
                        pending.push((
                            nested,
                            format!("{owner}.{}", source[name.byte_range()].trim_matches('`')),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
}
