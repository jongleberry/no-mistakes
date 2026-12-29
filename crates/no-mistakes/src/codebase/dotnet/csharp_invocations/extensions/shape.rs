use super::super::access::has_modifier;
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MethodShape {
    pub(super) extension: bool,
    pub(super) instance: bool,
    min: usize,
    max: usize,
}

impl MethodShape {
    pub(in super::super) fn parse(node: Node<'_>, source: &str) -> Self {
        let static_method = has_modifier(node, source, "static");
        let mut shape = Self {
            extension: false,
            instance: !static_method && node.kind() == "method_declaration",
            min: 0,
            max: 0,
        };
        if let Some(list) = node.child_by_field_name("parameters") {
            for child in list.children(&mut list.walk()) {
                match child.kind() {
                    "parameter" => {
                        if static_method && shape.max == 0 && has_modifier(child, source, "this") {
                            shape.extension = true;
                            continue;
                        }
                        shape.max = shape.max.saturating_add(1);
                        if !child
                            .children(&mut child.walk())
                            .any(|part| part.kind() == "=")
                        {
                            shape.min += 1;
                        }
                    }
                    "params" => shape.max = usize::MAX,
                    _ => {}
                }
            }
        }
        shape
    }

    pub(super) fn fits(self, count: usize) -> bool {
        (self.min..=self.max).contains(&count)
    }
}
