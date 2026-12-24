use tree_sitter::Node;

#[derive(Clone, Copy)]
pub struct ConditionalAccessContext<'tree> {
    pub nearest: Node<'tree>,
    pub outermost: Node<'tree>,
}

/// Finds the conditional-access operators whose binding chain contains an
/// invocation. `nearest` is the operator before the invocation; `outermost`
/// starts the full source chain.
pub fn conditional_access_context(node: Node<'_>) -> Option<ConditionalAccessContext<'_>> {
    if node.kind() != "invocation_expression" {
        return None;
    }
    let mut current = node;
    let mut nearest = None;
    let mut outermost = None;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "conditional_access_expression" => {
                let in_condition = parent
                    .child_by_field_name("condition")
                    .is_some_and(|condition| condition == current);
                if !in_condition && nearest.is_none() {
                    nearest = Some(parent);
                }
                outermost = Some(parent);
                current = parent;
            }
            "member_access_expression" | "element_access_expression"
                if parent.child_by_field_name("expression") == Some(current) =>
            {
                current = parent;
            }
            "postfix_unary_expression" => {
                current = parent;
            }
            "invocation_expression" if parent.child_by_field_name("function") == Some(current) => {
                current = parent;
            }
            _ => break,
        }
    }
    nearest.map(|nearest| ConditionalAccessContext {
        nearest,
        outermost: outermost.unwrap_or(nearest),
    })
}
