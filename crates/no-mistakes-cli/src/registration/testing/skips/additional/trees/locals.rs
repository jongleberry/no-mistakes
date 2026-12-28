use super::{children, field, Node};

/// Ruby resolves a bare name against earlier assignments in each enclosing
/// block, including the RSpec group that registered the example.
pub(super) fn bound(mut node: Node<'_>, source: &str) -> bool {
    let name = &source[node.byte_range()];
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "method" | "singleton_method" | "class" | "module" => break,
            "block" | "do_block"
                if parent
                    .child_by_field_name("parameters")
                    .is_some_and(|args| {
                        children(args).any(|arg| &source[arg.byte_range()] == name)
                    }) =>
            {
                return true
            }
            "body_statement" | "block_body" | "program"
                if children(parent)
                    .take_while(|n| n.start_byte() < node.start_byte())
                    .any(|n| {
                        matches!(n.kind(), "assignment" | "operator_assignment")
                            && field(n, "left", source) == name
                    }) =>
            {
                return true
            }
            _ => {}
        }
        node = parent;
    }
    false
}
