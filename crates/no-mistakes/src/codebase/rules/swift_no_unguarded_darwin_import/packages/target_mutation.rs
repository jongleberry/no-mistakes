use super::package_binding::{is_binding_name, is_shadowed};
use super::{grouped_value, identifier, member};
use tree_sitter::Node;

pub(super) fn targets_may_change(
    root: Node<'_>,
    arguments: Node<'_>,
    binding: &str,
    source: &str,
) -> bool {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node != arguments {
            if node.kind() == "simple_identifier"
                && identifier(node, source) == Some(binding)
                && reference_may_change_targets(node, source)
                && !is_shadowed(node, binding, source)
            {
                return true;
            }
            if cursor.goto_first_child() {
                continue;
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return false;
            }
        }
    }
}

fn reference_may_change_targets(reference: Node<'_>, source: &str) -> bool {
    let expression = enclosing_group(reference);
    let Some(parent) = expression.parent() else {
        return false;
    };
    if let Some((receiver, name)) = member(parent, source) {
        if receiver != expression {
            return false;
        }
        return match name {
            "targets" => !reads_array_metadata(parent, source),
            "name"
            | "platforms"
            | "products"
            | "dependencies"
            | "defaultLocalization"
            | "pkgConfig"
            | "providers"
            | "swiftLanguageModes"
            | "swiftLanguageVersions"
            | "cLanguageStandard"
            | "cxxLanguageStandard" => false,
            _ => true,
        };
    }
    !is_binding_name(parent, expression)
        && !matches!(
            parent.kind(),
            "pattern" | "navigation_suffix" | "value_argument_label" | "identifier"
        )
}

fn enclosing_group(mut expression: Node<'_>) -> Node<'_> {
    while let Some(parent) = expression.parent() {
        if grouped_value(parent) != Some(expression) {
            break;
        }
        expression = parent;
    }
    expression
}

fn reads_array_metadata(targets: Node<'_>, source: &str) -> bool {
    let expression = enclosing_group(targets);
    expression
        .parent()
        .and_then(|parent| member(parent, source))
        .is_some_and(|(receiver, name)| {
            receiver == expression
                && matches!(
                    name,
                    "count" | "isEmpty" | "startIndex" | "endIndex" | "indices" | "capacity"
                )
        })
}
