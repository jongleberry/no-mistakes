use super::{ancestors, has_token, named_children, text, KotlinSymbols};
use tree_sitter::Node;

fn name<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    node.child_by_field_name("name").map(|id| text(id, source))
}

fn property_name<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    let variable = named_children(node)
        .into_iter()
        .find(|n| n.kind() == "variable_declaration")?;
    identifier(variable, source)
}

fn identifier<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    named_children(node)
        .into_iter()
        .find(|n| n.kind() == "identifier")
        .map(|n| text(n, source))
}

fn declaration(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    let Some(parent) = node.parent() else { return };
    if !matches!(parent.kind(), "source_file" | "class_body") {
        return;
    }
    let Some(label) = name(node, source).or_else(|| property_name(node, source)) else {
        return;
    };
    if !has_token(node, ".") {
        return;
    }
    if named_children(node).iter().any(|n| {
        n.kind() == "modifiers" && super::declaration_facts::has_private_modifier(*n, source)
    }) {
        return;
    }
    let mut scope = symbols.namespace.clone();
    if let Some(owner) = parent.parent() {
        if !matches!(owner.kind(), "object_declaration" | "companion_object") {
            return;
        }
        let mut names = ancestors(node)
            .filter(|n| {
                matches!(
                    n.kind(),
                    "object_declaration" | "companion_object" | "class_declaration"
                )
            })
            .map(|n| name(n, source).unwrap_or("Companion"))
            .collect::<Vec<_>>();
        while let Some(part) = names.pop() {
            if !scope.is_empty() {
                scope.push('.');
            }
            scope.push_str(part);
        }
    }
    symbols.extensions.insert((scope, label.to_owned()));
}

pub(super) fn collect(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    match node.kind() {
        "function_declaration" | "property_declaration" => declaration(node, source, symbols),
        "identifier" if expression_name(node) => {
            symbols.accesses.insert(text(node, source).to_owned());
        }
        _ => {
            symbols
                .accesses
                .extend(operators(node).iter().copied().map(str::to_owned));
        }
    }
}

// Read names in expression positions, including implicit receivers inside
// lambdas. Import paths, declaration names and type names are not uses.
fn expression_name(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind().ends_with("_expression")
            || matches!(
                parent.kind(),
                "callable_reference"
                    | "block"
                    | "lambda_literal"
                    | "function_body"
                    | "property_declaration"
                    | "value_argument"
                    | "interpolation"
                    | "string_literal"
                    | "multiline_string_literal"
                    | "when_subject"
                    | "when_entry"
                    | "while_statement"
                    | "do_while_statement"
                    | "for_statement"
                    | "assignment"
                    | "collection_literal"
                    | "function_value_parameters"
                    | "property_delegate"
                    | "range_test"
            )
    })
}

fn operators(node: Node<'_>) -> &'static [&'static str] {
    match node.kind() {
        "binary_expression" | "unary_expression" | "assignment" => {
            let op = node.child_by_field_name("operator").map(|n| n.kind());
            operator_names(op, node.kind() == "unary_expression")
        }
        "in_expression" | "range_test" => &["contains"],
        "range_expression" if has_token(node, "..<") => &["rangeUntil"],
        "range_expression" => &["rangeTo"],
        "index_expression" => &["get", "set"],
        "call_expression" => &["invoke"],
        _ => &[],
    }
}

fn operator_names(op: Option<&str>, unary: bool) -> &'static [&'static str] {
    match op {
        Some("+") if unary => &["unaryPlus"],
        Some("-") if unary => &["unaryMinus"],
        Some("+") => &["plus"],
        Some("-") => &["minus"],
        Some("*") => &["times"],
        Some("/") => &["div"],
        Some("%") => &["rem"],
        Some("+=") => &["plusAssign", "plus"],
        Some("-=") => &["minusAssign", "minus"],
        Some("*=") => &["timesAssign", "times"],
        Some("/=") => &["divAssign", "div"],
        Some("%=") => &["remAssign", "rem"],
        Some("++") => &["inc"],
        Some("--") => &["dec"],
        Some("!") => &["not"],
        Some("<" | ">" | "<=" | ">=") => &["compareTo"],
        _ => &[],
    }
}
