use std::collections::HashMap;
use tree_sitter::Node;

/// Names are folder names, which file systems limit to 255 bytes. The limit also
/// stops constants that repeat each other from growing without end.
const MAX_TEXT_BYTES: usize = 255;

/// Value of each name in scope, or `None` when it is not one fixed string.
pub(super) type Constants = HashMap<String, Option<String>>;

/// String constants declared by top-level statements.
pub(super) fn top_level_constants(root: Node<'_>, source: &str) -> Constants {
    let mut constants = Constants::new();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        read_constant(statement, source, &mut constants);
    }
    constants
}

/// One declaration can hold several: `let login = "Login", cart = "Cart"`.
pub(super) struct Declaration<'t> {
    pub(super) is_let: bool,
    pub(super) bindings: Vec<(Node<'t>, Option<Node<'t>>)>,
}

pub(super) fn read_declaration<'t>(statement: Node<'t>, source: &str) -> Option<Declaration<'t>> {
    if statement.kind() != "property_declaration" {
        return None;
    }
    let mut bindings: Vec<(Node<'t>, Option<Node<'t>>)> = Vec::new();
    let mut cursor = statement.walk();
    for (index, child) in (0..).zip(statement.children(&mut cursor)) {
        match (statement.field_name_for_child(index), bindings.last_mut()) {
            (Some("name"), _) => bindings.push((child, None)),
            (Some("value"), Some(binding)) => binding.1 = Some(child),
            _ => {}
        }
    }
    let is_let = bindings.first().is_some_and(|(name, _)| {
        source[statement.start_byte()..name.start_byte()]
            .split_whitespace()
            .any(|word| word == "let")
    });
    Some(Declaration { is_let, bindings })
}

fn read_constant(statement: Node<'_>, source: &str, constants: &mut Constants) {
    let Some(declaration) = read_declaration(statement, source) else {
        return;
    };
    for (name, value) in declaration.bindings {
        let value = value
            .filter(|_| declaration.is_let)
            .and_then(|value| static_text(value, source, constants));
        // `#if` branches can declare one name twice; neither value is certain then.
        constants
            .entry(source[name.byte_range()].to_string())
            .and_modify(|known| *known = None)
            .or_insert(value);
    }
}

/// Whether an expression is only string literals. A name is not, even that of a
/// constant. Unlike a folder name, a URL or a path can have any length.
pub(super) fn is_static(node: Node<'_>, source: &str) -> bool {
    text_within(node, source, None, usize::MAX).is_some()
}

pub(super) fn static_text(node: Node<'_>, source: &str, constants: &Constants) -> Option<String> {
    text_within(node, source, Some(constants), MAX_TEXT_BYTES)
}

fn text_within(
    node: Node<'_>,
    source: &str,
    constants: Option<&Constants>,
    max_bytes: usize,
) -> Option<String> {
    let read = |node| text_within(node, source, constants, max_bytes);
    let text = &source[node.byte_range()];
    match node.kind() {
        "line_str_text" => Some(text.to_string()),
        // An escape is literal, but its source spelling is not a decoded folder name.
        "str_escaped_char" if constants.is_none() => Some(String::new()),
        "simple_identifier" => constants?.get(text)?.clone(),
        "interpolated_expression" => read(node.child_by_field_name("value")?),
        "line_string_literal" => {
            let mut cursor = node.walk();
            join_texts(node.named_children(&mut cursor).map(read), max_bytes)
        }
        "additive_expression" => {
            let side = |field| read(node.child_by_field_name(field)?);
            let plus = node.child_by_field_name("op")?.kind() == "+";
            plus.then(|| join_texts(["lhs", "rhs"].into_iter().map(side), max_bytes))?
        }
        _ => None,
    }
}

fn join_texts(parts: impl Iterator<Item = Option<String>>, max_bytes: usize) -> Option<String> {
    let mut text = String::new();
    for part in parts {
        text.push_str(&part?);
        if text.len() > max_bytes {
            return None;
        }
    }
    Some(text)
}
