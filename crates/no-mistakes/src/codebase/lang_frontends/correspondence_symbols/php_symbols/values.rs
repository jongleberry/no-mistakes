use super::{children, qualified, resolve_class, text, walk};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

pub(super) fn imports(node: Node<'_>, source: &str, mut visit: impl FnMut(bool, String, String)) {
    let grouped = node.child_by_field_name("body").is_some();
    let group_is_value = node.child_by_field_name("type").is_some();
    // For non-grouped `use function A\b, C\d;`, tree-sitter-php attaches `type`
    // to the first clause and it applies to every clause in the declaration.
    let decl_is_value = group_is_value
        || (!grouped
            && children(node)
                .find(|part| part.kind() == "namespace_use_clause")
                .is_some_and(|clause| clause.child_by_field_name("type").is_some()));
    let prefix = children(node)
        .find(|part| part.kind() == "namespace_name")
        .map_or("", |part| text(part, source).trim_start_matches('\\'));
    walk(node, |clause| {
        if clause.kind() != "namespace_use_clause" {
            return;
        }
        let is_value = decl_is_value || clause.child_by_field_name("type").is_some();
        let alias_node = clause.child_by_field_name("alias");
        let Some(target) = children(clause).find(|part| {
            Some(*part) != alias_node && matches!(part.kind(), "name" | "qualified_name")
        }) else {
            return;
        };
        let path = text(target, source).trim_start_matches('\\');
        let alias = alias_node.map_or_else(
            || path.rsplit('\\').next().unwrap_or(path),
            |alias| text(alias, source),
        );
        let full = qualified(prefix, path);
        visit(is_value, alias.to_ascii_lowercase(), full);
    });
}

pub(super) fn record_reference(
    node: Node<'_>,
    source: &str,
    namespace: &str,
    imported: &BTreeMap<String, String>,
    value_refs: &mut BTreeSet<String>,
) {
    if node.kind() == "function_call_expression" {
        if let Some(func) = node
            .child_by_field_name("function")
            .filter(|func| matches!(func.kind(), "qualified_name" | "relative_name"))
        {
            value_refs.insert(resolve_class(namespace, text(func, source), imported));
        }
        return;
    }
    if !matches!(node.kind(), "qualified_name" | "relative_name") {
        return;
    }
    if is_class_or_call_position(node) {
        return;
    }
    value_refs.insert(resolve_class(namespace, text(node, source), imported));
}

fn is_class_or_call_position(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    matches!(
        parent.kind(),
        "namespace_use_clause"
            | "object_creation_expression"
            | "class_constant_access_expression"
            | "scoped_call_expression"
            | "scoped_property_access_expression"
            | "base_clause"
            | "class_interface_clause"
            | "use_declaration"
            | "named_type"
    ) || (parent.kind() == "binary_expression"
        && parent
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "instanceof")
        && parent.child_by_field_name("right") == Some(node))
        || (parent.kind() == "function_call_expression"
            && parent.child_by_field_name("function") == Some(node))
}
