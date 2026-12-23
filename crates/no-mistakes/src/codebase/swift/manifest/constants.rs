use crate::codebase::swift::source::parse_tree;
use std::borrow::Cow;
use std::collections::HashMap;
use tree_sitter::Node;

/// Value of each top-level name, or `None` when it is not one fixed string.
type Constants = HashMap<String, Option<String>>;

/// Writes out the string arguments and list items of a manifest that are built
/// from top-level string constants (`name: login`, `"\(login)Tests"`), so the
/// manifest reader sees literals. Everything else keeps its text, including
/// `path:`, for which the reader has its own fallback.
pub(in crate::codebase::swift) fn expand_constants(source: &str) -> Cow<'_, str> {
    let tree = parse_tree(source);
    let mut constants = Constants::new();
    let mut cursor = tree.root_node().walk();
    for statement in tree.root_node().named_children(&mut cursor) {
        read_constant(statement, source, &mut constants);
    }
    let mut edits = Vec::new();
    collect_edits(tree.root_node(), source, &constants, &mut edits);
    if edits.is_empty() {
        return Cow::Borrowed(source);
    }
    let mut expanded = String::new();
    let mut position = 0;
    for (range, text) in edits {
        expanded.push_str(&source[position..range.start]);
        expanded.push_str(&text);
        position = range.end;
    }
    expanded.push_str(&source[position..]);
    Cow::Owned(expanded)
}

fn read_constant(statement: Node<'_>, source: &str, constants: &mut Constants) {
    if statement.kind() != "property_declaration" {
        return;
    }
    let Some(name) = statement.child_by_field_name("name") else {
        return;
    };
    let is_let = source[statement.start_byte()..name.start_byte()]
        .split_whitespace()
        .any(|word| word == "let");
    let value = statement
        .child_by_field_name("value")
        .filter(|_| is_let)
        .and_then(|value| static_text(value, source, constants));
    // `#if` branches can declare one name twice; neither value is certain then.
    constants
        .entry(source[name.byte_range()].to_string())
        .and_modify(|known| *known = None)
        .or_insert(value);
}

fn collect_edits(
    node: Node<'_>,
    source: &str,
    constants: &Constants,
    edits: &mut Vec<(std::ops::Range<usize>, String)>,
) {
    // Parameters and local names can hide a constant inside these.
    if matches!(
        node.kind(),
        "function_declaration" | "lambda_literal" | "class_declaration"
    ) {
        return;
    }
    // Only a complete value: in `login.lowercased()` the name is just a part.
    let complete = node.parent().is_some_and(|parent| {
        parent.kind() == "array_literal"
            || (parent.kind() == "value_argument" && !is_path(parent, source))
    });
    if complete {
        if let Some(text) = static_text(node, source, constants) {
            let literal = format!("\"{text}\"");
            if literal != source[node.byte_range()] {
                edits.push((node.byte_range(), literal));
            }
            return;
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_edits(child, source, constants, edits);
    }
}

fn is_path(argument: Node<'_>, source: &str) -> bool {
    argument
        .child_by_field_name("name")
        .is_some_and(|name| &source[name.byte_range()] == "path")
}

fn static_text(node: Node<'_>, source: &str, constants: &Constants) -> Option<String> {
    let text = &source[node.byte_range()];
    match node.kind() {
        "line_str_text" => Some(text.to_string()),
        "simple_identifier" => constants.get(text)?.clone(),
        "interpolated_expression" => {
            static_text(node.child_by_field_name("value")?, source, constants)
        }
        "line_string_literal" => {
            let mut cursor = node.walk();
            node.named_children(&mut cursor)
                .map(|part| static_text(part, source, constants))
                .collect()
        }
        "additive_expression" => {
            let side = |field| static_text(node.child_by_field_name(field)?, source, constants);
            let plus = node.child_by_field_name("op")?.kind() == "+";
            plus.then_some(side("lhs")? + &side("rhs")?)
        }
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
