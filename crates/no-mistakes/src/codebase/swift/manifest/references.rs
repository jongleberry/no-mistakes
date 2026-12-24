use super::helpers::{is_target_type, return_type};
use tree_sitter::Node;

/// Whether `.target(name:)` at `offset` names a dependency of a target.
pub(super) fn is_dependency(root: Node<'_>, source: &str, offset: usize) -> bool {
    let mut next = root.descendant_for_byte_range(offset, offset + 1);
    let before = source[..offset].rsplit(|part: char| !part.is_alphanumeric());
    let owner = before.take(1).next().unwrap_or_default();
    if next.is_some_and(|node| is_dependency_type(owner, node, source)) {
        return true;
    }
    while let Some(node) = next {
        let text = |child: Node<'_>| &source[child.byte_range()];
        let label = node.child_by_field_name("name").map(text);
        let mut cursor = node.walk();
        let found = match node.kind() {
            // `dependencies: [...]`, or `uses: [...]` of a function or a type
            // that declares `uses` as dependencies.
            "value_argument" => label.is_some_and(|label| {
                label == "dependencies" || is_declared_as(is_dependency_list, label, root, source)
            }),
            "function_declaration" => is_dependency_type(return_type(node, source), node, source),
            "property_declaration" => node.named_children(&mut cursor).any(|child| {
                child.kind() == "type_annotation" && is_dependency_type(text(child), node, source)
            }),
            // `{ (name: String) -> Target.Dependency in ... }`, not its parameters.
            "lambda_literal" => node.child_by_field_name("type").is_some_and(|declared| {
                text(declared).contains("->") && is_dependency_type(text(declared), node, source)
            }),
            // `target.dependencies.append(...)` and `target.dependencies += [...]`.
            "call_expression" | "assignment" => node.named_child(0).is_some_and(|changed| {
                let changed = text(changed);
                let list = changed.strip_suffix(".append").unwrap_or(changed);
                is_declared_as(is_dependency_list, list, root, source)
                    || (list.to_ascii_lowercase().ends_with("dependencies")
                        && !is_declared_as(is_target_type, list, root, source))
            }),
            _ => false,
        };
        if found {
            return true;
        }
        next = node.parent();
    }
    false
}

fn is_dependency_list(declared: &str) -> bool {
    declared.contains("Target.Dependency")
}

/// Whether `is_type` holds for the type of every variable and parameter called
/// `name`: `var shared: [Target.Dependency] = []` or `= [Target.Dependency]()`.
fn is_declared_as(is_type: fn(&str) -> bool, name: &str, root: Node<'_>, source: &str) -> bool {
    let text = |node: Node<'_>| &source[node.byte_range()];
    let mut is_declared = false;
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let mut cursor = node.walk();
        let mut parts = node.named_children(&mut cursor);
        let is_named = match node.kind() {
            "property_declaration" => {
                parts.any(|part| part.kind() == "pattern" && text(part) == name)
            }
            "parameter" => {
                parts.any(|part| part.kind() == "simple_identifier" && text(part) == name)
            }
            _ => false,
        };
        if is_named {
            let declaration: String = text(node).split_whitespace().collect();
            let (head, value) = declaration.split_once('=').unwrap_or((&declaration, ""));
            let declared = match head.split_once(':') {
                Some((_, declared)) => declared.trim_start_matches("inout"),
                None => value.split('(').next().unwrap_or_default(),
            };
            if !is_type(declared) {
                return false;
            }
            is_declared = true;
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    is_declared
}

/// Whether a type is a dependency, or returns one: parameters come before the
/// last `->`. `Self` is the type around `node`.
fn is_dependency_type(name: &str, node: Node<'_>, source: &str) -> bool {
    let returned = name.rsplit("->").next().unwrap_or(name);
    let mut words = returned.split(|part: char| !part.is_alphanumeric());
    returned.contains("Dependency")
        || (words.any(|word| word == "Self")
            && std::iter::successors(Some(node), |node| node.parent())
                .find(|node| node.kind() == "class_declaration")
                .and_then(|around| around.child_by_field_name("name"))
                .is_some_and(|around| source[around.byte_range()].contains("Dependency")))
}
