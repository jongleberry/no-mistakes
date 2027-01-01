use super::{helpers::property_name, scope::is_label, SwiftExportFacts};
use tree_sitter::Node;

impl SwiftExportFacts {
    pub(super) fn record_possible_use(&mut self, node: Node<'_>, source: &str) {
        match node.kind() {
            "class_declaration" if coding_type(node, source) => {
                if let Some(body) = node.child_by_field_name("body") {
                    for property in body.named_children(&mut body.walk()) {
                        if stored(property, source) {
                            if let Some((name, _, _)) = property_name(property, source) {
                                self.serialized.insert(name);
                            }
                        }
                    }
                }
            }
            "simple_identifier" | "type_identifier" if !is_label(node) => {
                if let Some(parent) = node.parent() {
                    if parent.kind() == "pattern"
                        || parent.child_by_field_name("name") == Some(node)
                    {
                        return;
                    }
                }
                self.local_uses
                    .insert(source[node.byte_range()].trim_matches('`').to_owned());
            }
            _ => {}
        }
    }
}

fn coding_type(node: Node<'_>, source: &str) -> bool {
    node.named_children(&mut node.walk()).any(|child| {
        child.kind() == "inheritance_specifier"
            && matches!(
                source[child.byte_range()]
                    .trim()
                    .trim_start_matches("Swift."),
                "Codable" | "Encodable" | "Decodable"
            )
    })
}

fn stored(node: Node<'_>, source: &str) -> bool {
    if node.kind() != "property_declaration" {
        return false;
    }
    !node.named_children(&mut node.walk()).any(|child| {
        child.kind() == "computed_property"
            || (child.kind() == "modifiers"
                && child
                    .named_children(&mut child.walk())
                    .any(|m| matches!(&source[m.byte_range()], "static" | "class")))
    })
}
