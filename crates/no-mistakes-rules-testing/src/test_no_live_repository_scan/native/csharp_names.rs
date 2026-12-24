use std::collections::HashSet;
use std::ops::Range;
use tree_sitter::Node;

/// Names that a C# file gives a meaning of its own.
pub(super) struct OwnNames {
    /// Declared types and `using` aliases, which count in the whole file.
    types: HashSet<String>,
    /// Properties, fields, parameters and locals, with the bytes that see them.
    values: Vec<(String, Range<usize>)>,
}

impl OwnNames {
    pub(super) fn collect(root: Node<'_>, source: &str) -> Self {
        let mut own = Self {
            types: HashSet::new(),
            values: Vec::new(),
        };
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or("").trim();
            let name = || node.child_by_field_name("name").map(|n| text(n).to_owned());
            if node.kind() == "using_directive" {
                own.types.extend(own_alias(text(node)));
            } else if is_type(node) || node.kind() == "enum_declaration" {
                own.types.extend(name());
            } else if let Some(scope) = value_scope(node) {
                own.values
                    .extend(name().map(|name| (name, scope.byte_range())));
            }
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
        own
    }

    /// Whether `written`, used where a type is expected, is the type `name` of
    /// `System.IO`. The short name counts without a `using`, because the project
    /// can import it for every file (`ImplicitUsings`).
    pub(super) fn is_system_io_type(&self, written: &str, name: &str) -> bool {
        let written = written.trim().trim_start_matches("global::");
        written.strip_prefix("System.IO.") == Some(name)
            || (written == name && !self.types.contains(name))
    }

    /// The same for the receiver of a member at byte `at`, where a value of
    /// that name in scope wins over the type.
    pub(super) fn is_system_io(&self, written: &str, name: &str, at: usize) -> bool {
        self.is_system_io_type(written, name)
            && !self
                .values
                .iter()
                .any(|(own, scope)| own == written.trim() && scope.contains(&at))
    }
}

fn is_type(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "class_declaration" | "struct_declaration" | "record_declaration" | "interface_declaration"
    )
}

/// The node that sees the value `node` declares, if it declares one.
fn value_scope(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "property_declaration" => enclosing_type(node),
        // The owner of the parameter list: a method, a lambda, or a record.
        "parameter" => node.parent()?.parent(),
        "variable_declarator" => {
            let mut current = node;
            while let Some(parent) = current.parent() {
                match parent.kind() {
                    "block" => return Some(parent),
                    "field_declaration" | "event_field_declaration" => {
                        return enclosing_type(parent)
                    }
                    _ => current = parent,
                }
            }
            Some(current)
        }
        _ => None,
    }
}

fn enclosing_type(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(node.parent(), Node::parent).find(|n| is_type(*n))
}

/// The name in `using Name = Other.Type;`, unless it is the `System.IO` type.
fn own_alias(directive: &str) -> Option<String> {
    let (left, target) = directive.split_once('=')?;
    let name = left.split_whitespace().last()?;
    let target = target.trim().trim_end_matches(';').trim();
    let target = target.trim_start_matches("global::");
    (target.strip_prefix("System.IO.") != Some(name)).then(|| name.to_owned())
}
