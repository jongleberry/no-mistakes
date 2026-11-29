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
            "lambda_literal" if child.kind() == "statements" => scope
                .child_by_field_name("type")
                .and_then(|signature| child_of_kind(signature, "lambda_function_type_parameters"))
                .is_some_and(|parameters| {
                    parameters_bind(parameters, "lambda_parameter", binding, source)
                }),
            "for_statement" if child.kind() == "statements" => scope
                .child_by_field_name("item")
                .is_some_and(|item| pattern_binds(item, binding, source)),
            "if_statement" | "while_statement"
                if child_of_kind(scope, "statements") == Some(child) =>
            {
                fields_bind(scope, "bound_identifier", binding, source)
            }
            _ => false,
        };
        if shadowed {
            return true;
        }
        child = scope;
    }
    false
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
    if fields_bind(pattern, "bound_identifier", binding, source) {
        return true;
    }
    let mut cursor = pattern.walk();
    let matches = pattern
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "pattern")
        .any(|child| pattern_binds(child, binding, source));
    matches
}

fn fields_bind(scope: Node<'_>, field: &str, binding: &str, source: &str) -> bool {
    let mut cursor = scope.walk();
    let matches = scope
        .children_by_field_name(field, &mut cursor)
        .any(|name| {
            name.kind() == "simple_identifier" && identifier(name, source) == Some(binding)
        });
    matches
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
    let mut cursor = parent.walk();
    ["name", "external_name", "bound_identifier"]
        .into_iter()
        .any(|field| {
            parent
                .children_by_field_name(field, &mut cursor)
                .any(|node| node == expression)
        })
}
