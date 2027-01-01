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
        "multi_variable_declaration" => components(node, source, symbols),
        "string_content" if text(node, source) == "$" => {
            if let Some(label) = template_label(node, source) {
                symbols.accesses.insert(label.to_owned());
            }
        }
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
        "for_statement" => &["iterator", "hasNext", "next"],
        "property_delegate" if node.parent().is_some_and(|p| has_token(p, "var")) => {
            &["provideDelegate", "getValue", "setValue"]
        }
        "property_delegate" => &["provideDelegate", "getValue"],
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

// The grammar can emit two string_content tokens for a short template.
// Only inspect the token after an unescaped dollar. Braced expressions
// and raw string interpolations already have their own expression nodes.
fn template_label<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    static LABEL: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let next = node
        .next_named_sibling()
        .filter(|n| n.kind() == "string_content")?;
    LABEL
        .get_or_init(|| regex::Regex::new(r"^(?:[\p{L}_][\p{L}_\p{Nd}]*|`[^`\r\n]+`)").unwrap())
        .find(text(next, source))
        .map(|m| m.as_str())
}

fn components(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    for (index, binding) in named_children(node)
        .into_iter()
        .filter(|n| n.kind() == "variable_declaration")
        .enumerate()
    {
        // An underscore consumes a position without calling that component.
        if identifier(binding, source) != Some("_") {
            symbols.accesses.insert(format!("component{}", index + 1));
        }
    }
}
