use super::{helpers::pattern_name, scope::is_label, SwiftExportFacts};
use tree_sitter::Node;

impl SwiftExportFacts {
    pub(super) fn record_possible_use(&mut self, node: Node<'_>, source: &str) {
        match node.kind() {
            "class_declaration" | "protocol_declaration" => self.record_part(node, source),
            "simple_identifier" | "type_identifier" if !is_label(node) => {
                if let Some(parent) = node.parent() {
                    // A shorthand capture reads the outer binding. An explicit
                    // capture alias, tuple label or trailing closure label does not.
                    let capture = parent.kind() == "capture_list_item"
                        && parent.child_by_field_name("value").is_none();
                    if parent.kind() == "pattern"
                        || (parent.child_by_field_name("name") == Some(node) && !capture)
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

impl SwiftExportFacts {
    fn record_part(&mut self, node: Node<'_>, source: &str) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut part = crate::codebase::native_contracts::TypePart {
            identity: identity(node, source),
            contract: node.kind() == "protocol_declaration",
            extension: super::helpers::is_extension(node, source),
            ..Default::default()
        };
        for base in node
            .named_children(&mut node.walk())
            .filter(|n| n.kind() == "inheritance_specifier")
        {
            part.bases.push(source[base.byte_range()].trim().to_owned());
        }
        for member in body.named_children(&mut body.walk()) {
            let mut cursor = member.walk();
            let names = member.children_by_field_name("name", &mut cursor);
            for binding in names {
                let decl = match member.kind() {
                    "property_declaration" | "protocol_property_declaration" => {
                        pattern_name(binding, source)
                    }
                    "function_declaration" | "protocol_function_declaration" => {
                        super::helpers::decl_name(member, source)
                    }
                    _ => continue,
                };
                let Some((name, _, _)) = decl else { continue };
                if stored(member, source) {
                    part.stored.push(name.clone());
                }
                if member.named_child(0).is_some_and(|mods| {
                    mods.kind() == "modifiers"
                        && mods
                            .named_children(&mut mods.walk())
                            .any(|m| &source[m.byte_range()] == "override")
                }) {
                    self.overrides.insert(name.clone());
                }
                part.members.push(name);
            }
        }
        self.contracts.push(part);
    }
}

fn identity(node: Node<'_>, source: &str) -> String {
    let mut names = Vec::new();
    let mut current = Some(node);
    while let Some(owner) = current {
        if matches!(owner.kind(), "class_declaration" | "protocol_declaration") {
            if let Some(name) = owner.child_by_field_name("name") {
                names.push(source[name.byte_range()].trim_matches('`'));
            }
        }
        current = owner.parent();
    }
    names.reverse();
    names.join(".")
}
