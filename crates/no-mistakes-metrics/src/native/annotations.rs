use tree_sitter::Node;

/// Only descend into modifier lists. An annotation on a parameter or a
/// declaration inside the body must never change this callable's directive.
pub fn declaration_line(node: Node<'_>) -> Option<u32> {
    let mut cursor = node.walk();
    let mut annotated = false;
    for child in node.children(&mut cursor) {
        if child.is_extra() {
            continue;
        }
        match child.kind() {
            "attribute_list" | "annotation" | "marker_annotation" | "attribute" => annotated = true,
            "modifiers" => {
                let mut modifiers = child.walk();
                for modifier in child.children(&mut modifiers).filter(|m| !m.is_extra()) {
                    if matches!(
                        modifier.kind(),
                        "annotation" | "marker_annotation" | "attribute"
                    ) {
                        annotated = true;
                    } else {
                        return annotated.then(|| modifier.start_position().row as u32 + 1);
                    }
                }
            }
            _ => return annotated.then(|| child.start_position().row as u32 + 1),
        }
    }
    None
}
