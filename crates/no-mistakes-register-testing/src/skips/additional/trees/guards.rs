use super::{field, Node};

/// The left operand and the condition execute before any branch is chosen.
pub(super) fn guards(parent: Node<'_>, child: Node<'_>, source: &str) -> bool {
    match parent.kind() {
        "binary" | "binary_expression" => {
            if parent.child_by_field_name("right") != Some(child) {
                return false;
            }
            let operator = field(parent, "operator", source);
            matches!(operator, "&&" | "||" | "??")
                || operator.eq_ignore_ascii_case("and")
                || operator.eq_ignore_ascii_case("or")
        }
        "if_statement"
        | "if"
        | "unless"
        | "if_modifier"
        | "unless_modifier"
        | "switch_statement"
        | "case"
        | "conditional"
        | "conditional_expression"
        | "while_statement"
        | "while"
        | "until"
        | "while_modifier"
        | "until_modifier" => parent.child_by_field_name("condition") != Some(child),
        _ => false,
    }
}
