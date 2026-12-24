use std::collections::HashSet;
use tree_sitter::Node;

/// Names that a C# file gives a meaning of its own.
pub(super) struct OwnNames(HashSet<String>);

impl OwnNames {
    pub(super) fn collect(root: Node<'_>, source: &str) -> Self {
        let mut names = HashSet::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or("").trim();
            if node.kind() == "using_directive" {
                names.extend(own_alias(text(node)));
            } else if matches!(
                node.kind(),
                "class_declaration"
                    | "struct_declaration"
                    | "record_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "property_declaration"
                    | "variable_declarator"
                    | "parameter"
            ) {
                names.extend(
                    node.child_by_field_name("name")
                        .map(|name| text(name).to_owned()),
                );
            }
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
        Self(names)
    }

    /// Whether `written` is the type `name` of `System.IO`. The short name
    /// counts without a `using`, because the project can import it for every
    /// file (`ImplicitUsings`).
    pub(super) fn is_system_io(&self, written: &str, name: &str) -> bool {
        let written = written.trim().trim_start_matches("global::");
        written.strip_prefix("System.IO.") == Some(name)
            || (written == name && !self.0.contains(name))
    }
}

/// The name in `using Name = Other.Type;`, unless it is the `System.IO` type.
fn own_alias(directive: &str) -> Option<String> {
    let (left, target) = directive.split_once('=')?;
    let name = left.split_whitespace().last()?;
    let target = target.trim().trim_end_matches(';').trim();
    let target = target.trim_start_matches("global::");
    (target.strip_prefix("System.IO.") != Some(name)).then(|| name.to_owned())
}
