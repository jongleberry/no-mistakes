use crate::fx::FxHashSet;
use tree_sitter::Node;

/// An unsealed partial class can have derived runners even if this part
/// declares no base. A sealed class only needs its own filter to match.
pub(super) fn covered<'a>(
    node: Node<'_>,
    source: &'a str,
    required_owners: &mut FxHashSet<&'a str>,
) -> bool {
    let mut sealed = false;
    let mut may_inherit = false;
    for child in node.named_children(&mut node.walk()) {
        match child.kind() {
            "base_list" => may_inherit = true,
            "modifier" => match &source[child.byte_range()] {
                "abstract" | "partial" => may_inherit = true,
                "sealed" => sealed = true,
                _ => {}
            },
            _ => {}
        }
    }
    if !may_inherit {
        return true;
    }
    if !sealed {
        return false;
    }
    // VSTest matches substrings. A nested type's fully qualified name
    // includes its enclosing class, so the same filter covers both.
    let owner = node
        .parent()
        .and_then(|body| body.parent())
        .filter(|parent| parent.kind() == "class_declaration")
        .unwrap_or(node);
    let Some(name) = owner.child_by_field_name("name") else {
        return false;
    };
    required_owners.insert(super::identifier(&source[name.byte_range()]));
    true
}
