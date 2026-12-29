use super::super::ancestors;
use super::{children, class_spelling, spelling, text};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) fn dispatch(
    call: Node<'_>,
    source: &str,
    namespace: &str,
    imports: &BTreeMap<String, String>,
) -> Option<String> {
    let method = call.child_by_field_name("name")?;
    if method.kind() != "name" || !text(method, source).eq_ignore_ascii_case("dispatch") {
        return None;
    }
    let scope = call.child_by_field_name("scope")?;
    let raw = text(scope, source);
    match scope.kind() {
        "name" | "qualified_name" | "relative_name" => {
            Some(class_spelling(namespace, raw, imports))
        }
        "relative_scope"
            if raw.eq_ignore_ascii_case("self") || raw.eq_ignore_ascii_case("static") =>
        {
            let owner = ancestors(call).find(|node| {
                matches!(
                    node.kind(),
                    "class_declaration"
                        | "anonymous_class"
                        | "trait_declaration"
                        | "enum_declaration"
                )
            })?;
            // Only a named class supplies a job identity. A concrete class can
            // dispatch itself, but don't guess which subclass inherits the call.
            if owner.kind() != "class_declaration"
                || (raw.eq_ignore_ascii_case("static")
                    && children(owner).any(|child| child.kind() == "abstract_modifier"))
            {
                return None;
            }
            Some(spelling(
                namespace,
                text(owner.child_by_field_name("name")?, source),
            ))
        }
        _ => None,
    }
}
