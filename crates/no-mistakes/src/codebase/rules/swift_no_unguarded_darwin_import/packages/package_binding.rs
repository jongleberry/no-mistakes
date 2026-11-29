use super::identifier;
use tree_sitter::Node;

pub(super) fn is_shadowed(mut child: Node<'_>, binding: &str, source: &str) -> bool {
    while let Some(scope) = child.parent() {
        let shadowed = match scope.kind() {
            "statements" => earlier_declaration(child, binding, source),
            "function_declaration" | "init_declaration" | "subscript_declaration"
                if scope.child_by_field_name("body") == Some(child) =>
            {
                parameters_bind(scope, "parameter", binding, source)
            }
            "lambda_literal" if child.kind() == "statements" => {
                lambda_binds(scope, binding, source)
            }
            "for_statement" if child.kind() == "statements" => scope
                .child_by_field_name("item")
                .is_some_and(|item| pattern_binds(item, binding, source)),
            "if_statement" | "while_statement" | "guard_statement" => {
                condition_binds(scope, child, binding, source)
            }
            "switch_entry" if child.kind() != "switch_pattern" => {
                let mut cursor = scope.walk();
                let matches = scope
                    .named_children(&mut cursor)
                    .filter(|pattern| pattern.kind() == "switch_pattern")
                    .filter_map(|pattern| child_of_kind(pattern, "pattern"))
                    .any(|pattern| pattern_binds(pattern, binding, source));
                matches
            }
            "catch_block" if child.kind() != "pattern" => scope
                .child_by_field_name("error")
                .is_some_and(|pattern| pattern_binds(pattern, binding, source)),
            _ => false,
        };
        if shadowed {
            return true;
        }
        child = scope;
    }
    false
}

fn lambda_binds(scope: Node<'_>, binding: &str, source: &str) -> bool {
    scope
        .child_by_field_name("captures")
        .is_some_and(|captures| parameters_bind(captures, "capture_list_item", binding, source))
        || scope
            .child_by_field_name("type")
            .and_then(|signature| child_of_kind(signature, "lambda_function_type_parameters"))
            .is_some_and(|parameters| {
                parameters_bind(parameters, "lambda_parameter", binding, source)
            })
}

fn condition_binds(scope: Node<'_>, child: Node<'_>, binding: &str, source: &str) -> bool {
    let mut cursor = scope.walk();
    let mut boundary = (child.kind() == "statements").then_some(child.start_byte());
    for token in scope
        .children(&mut cursor)
        .take_while(|node| *node != child)
    {
        match token.kind() {
            "else" => return false,
            "," if child.kind() != "statements" => boundary = Some(token.start_byte()),
            _ => {}
        }
    }
    boundary.is_some_and(|end| {
        scope
            .children_by_field_name("bound_identifier", &mut cursor)
            .any(|name| name.end_byte() <= end && binds_name(name, binding, source))
    })
}

fn earlier_declaration(mut child: Node<'_>, binding: &str, source: &str) -> bool {
    while let Some(statement) = child.prev_named_sibling() {
        let matches = match statement.kind() {
            "property_declaration" => {
                let mut cursor = statement.walk();
                let matches = statement
                    .children_by_field_name("name", &mut cursor)
                    .any(|name| pattern_binds(name, binding, source));
                matches
            }
            "guard_statement" => fields_bind(statement, "bound_identifier", binding, source),
            _ => false,
        };
        if matches {
            return true;
        }
        child = statement;
    }
    false
}

fn pattern_binds(pattern: Node<'_>, binding: &str, source: &str) -> bool {
    pattern_binds_with_modifier(pattern, binding, source, false)
}

fn pattern_binds_with_modifier(
    pattern: Node<'_>,
    binding: &str,
    source: &str,
    binds_values: bool,
) -> bool {
    if fields_bind(pattern, "bound_identifier", binding, source) {
        return true;
    }
    let binds_values = binds_values || child_of_kind(pattern, "value_binding_pattern").is_some();
    let mut cursor = pattern.walk();
    let matches = pattern.named_children(&mut cursor).any(|child| {
        (child.kind() == "pattern"
            && pattern_binds_with_modifier(child, binding, source, binds_values))
            || (binds_values
                && child.kind() == "simple_identifier"
                && pattern.child_count() == 1
                && identifier(child, source) == Some(binding))
    });
    matches
}

fn fields_bind(scope: Node<'_>, field: &str, binding: &str, source: &str) -> bool {
    let mut cursor = scope.walk();
    let matches = scope
        .children_by_field_name(field, &mut cursor)
        .any(|name| binds_name(name, binding, source));
    matches
}

fn binds_name(name: Node<'_>, binding: &str, source: &str) -> bool {
    name.kind() == "simple_identifier" && identifier(name, source) == Some(binding)
}

fn parameters_bind(scope: Node<'_>, kind: &str, binding: &str, source: &str) -> bool {
    let mut cursor = scope.walk();
    let matches = scope
        .named_children(&mut cursor)
        .filter(|child| child.kind() == kind)
        .any(|parameter| fields_bind(parameter, "name", binding, source));
    matches
}

fn child_of_kind<'tree>(scope: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = scope.walk();
    let child = scope
        .named_children(&mut cursor)
        .find(|node| node.kind() == kind);
    child
}

pub(super) fn is_binding_name(parent: Node<'_>, expression: Node<'_>) -> bool {
    if parent.kind() == "capture_list_item" && parent.child_by_field_name("value").is_none() {
        return false;
    }
    let mut cursor = parent.walk();
    ["name", "external_name", "bound_identifier"]
        .into_iter()
        .any(|field| {
            parent
                .children_by_field_name(field, &mut cursor)
                .any(|node| node == expression)
        })
}
