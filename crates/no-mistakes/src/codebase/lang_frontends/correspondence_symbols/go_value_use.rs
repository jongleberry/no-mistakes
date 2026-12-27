fn is_go_value_use(node: Node<'_>, parent: Node<'_>) -> bool {
    match parent.kind() {
        "expression_list" => parent.parent().is_some_and(|container| {
            !matches!(
                container.kind(),
                "short_var_declaration"
                    | "range_clause"
                    | "receive_statement"
                    | "type_switch_statement"
            ) || (container.child_by_field_name("left") != Some(parent)
                && container.child_by_field_name("alias") != Some(parent))
                || (matches!(container.kind(), "receive_statement" | "range_clause")
                    && !declares_range_variables(container))
        }),
        "binary_expression"
        | "unary_expression"
        | "index_expression"
        | "slice_expression"
        | "parenthesized_expression"
        | "argument_list"
        | "return_statement"
        | "send_statement"
        | "inc_statement"
        | "dec_statement"
        | "variadic_argument"
        | "expression_switch_statement"
        | "type_assertion_expression"
        | "type_conversion_expression" => parent.child_by_field_name("name") != Some(node),
        "array_type" => parent.child_by_field_name("length") == Some(node),
        "range_clause" => parent.child_by_field_name("right") == Some(node),
        "type_switch_statement" => parent.child_by_field_name("value") == Some(node),
        "literal_element" => !is_unproven_key(parent),
        "selector_expression" => parent.child_by_field_name("operand") == Some(node),
        // The condition of `for ready {}` is a plain child.
        "for_statement" => true,
        "if_statement" | "for_clause" => parent.child_by_field_name("condition") == Some(node),
        _ => false,
    }
}

/// `rate` in `config{rate: 3}` names a field. Only a literal written with a map
/// or array type has values as keys; any other key is not a proven use.
fn is_unproven_key(element: Node<'_>) -> bool {
    let Some(pair) = element
        .parent()
        .filter(|pair| pair.kind() == "keyed_element" && pair.named_child(0) == Some(element))
    else {
        return false;
    };
    !pair
        .parent()
        .and_then(|body| body.parent())
        .and_then(|literal| literal.child_by_field_name("type"))
        .is_some_and(|ty| {
            matches!(
                ty.kind(),
                "map_type" | "array_type" | "slice_type" | "implicit_length_array_type"
            )
        })
}
