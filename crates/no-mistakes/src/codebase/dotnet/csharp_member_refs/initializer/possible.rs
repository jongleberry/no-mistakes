use super::{extract_type_name, value_type, Candidate, Node};

// Operators, indexers and fluent calls may preserve their receiver. Retain
// construction evidence without treating an argument as the call result.
pub(super) fn constructed(node: Node<'_>, source: &str, candidates: &mut Vec<Candidate<'_>>) {
    candidates.extend(
        constructions(node, source)
            .into_iter()
            .map(Candidate::Branch),
    );
}

fn constructions(node: Node<'_>, source: &str) -> Vec<String> {
    let mut types = Vec::new();
    let mut pending = vec![node];
    while let Some(expr) = pending.pop() {
        match expr.kind() {
            "object_creation_expression" => {
                if let Some(name) = expr
                    .child_by_field_name("type")
                    .and_then(|n| extract_type_name(n, source))
                {
                    types.push(name);
                }
            }
            "argument_list" | "bracketed_argument_list" => {}
            _ => pending.extend(expr.named_children(&mut expr.walk())),
        }
    }
    types
}

pub(super) fn parameter_type(node: Node<'_>, source: &str, awaited: bool) -> Option<String> {
    let mut current = node.parent()?;
    while !matches!(
        current.kind(),
        "method_declaration"
            | "local_function_statement"
            | "lambda_expression"
            | "constructor_declaration"
    ) {
        current = current.parent()?;
    }
    let parameters = current.child_by_field_name("parameters")?;
    let mut cursor = parameters.walk();
    let param = parameters.named_children(&mut cursor).find(|p| {
        p.child_by_field_name("name")
            .is_some_and(|n| source[n.byte_range()] == source[node.byte_range()])
    })?;
    value_type(param.child_by_field_name("type")?, source, awaited)
}

pub(super) fn switch_arms<'a>(
    node: Node<'a>,
    source: &str,
    awaited: bool,
    stack: &mut Vec<(Node<'a>, bool)>,
    candidates: &mut Vec<Candidate<'a>>,
) {
    for arm in node
        .named_children(&mut node.walk())
        .filter(|n| n.kind() == "switch_expression_arm")
    {
        let mut cursor = arm.walk();
        let Some(value) = arm
            .named_children(&mut cursor)
            .filter(|n| !n.is_extra())
            .last()
        else {
            continue;
        };
        // A pattern can bind the governing value itself.
        if value.kind() == "identifier"
            && arm
                .named_child(0)
                .and_then(|pattern| pattern.child_by_field_name("name"))
                .is_some_and(|binding| source[binding.byte_range()] == source[value.byte_range()])
        {
            if let Some(input) = node.named_child(0) {
                constructed(input, source, candidates);
            }
        }
        stack.push((value, awaited));
    }
}

pub(in super::super) fn arguments(method: Node<'_>, source: &str) -> Vec<String> {
    let mut types = Vec::new();
    if let Some(args) = method
        .parent()
        .and_then(|call| call.child_by_field_name("arguments"))
    {
        for arg in args.named_children(&mut args.walk()) {
            types.extend(constructions(arg, source));
        }
    }
    types
}

pub(in super::super) fn generic_return(ty: Node<'_>, name: &str, source: &str) -> bool {
    let Some(parameters) = ty
        .parent()
        .and_then(|decl| decl.child_by_field_name("type_parameters"))
    else {
        return false;
    };
    let mut cursor = parameters.walk();
    let found = parameters.named_children(&mut cursor).any(|p| {
        p.child_by_field_name("name")
            .is_some_and(|n| &source[n.byte_range()] == name)
    });
    found
}
