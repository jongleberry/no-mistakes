use no_mistakes_metrics::duplication::{DuplicationTokenKind as Kind, SourceToken, TokenEncoder};
use tree_sitter::Node;

pub(super) fn is_declaration(node: Node<'_>) -> bool {
    node.kind() == "use_declaration"
        || (node.kind() == "mod_item" && node.child_by_field_name("body").is_none())
}

pub(super) fn classify(node: Node<'_>, text: &str, after_member: bool) -> (Kind, bool) {
    match node.kind() {
        "primitive_type" | "self" | "crate" | "super" | "mutable_specifier" => {
            (Kind::Keyword, false)
        }
        "identifier" | "type_identifier" if matches!(text, "Self" | "static") => {
            (Kind::Keyword, false)
        }
        "field_identifier" | "shorthand_field_identifier" => (Kind::Identifier, true),
        "identifier" | "type_identifier" | "metavariable" => {
            let fixed = after_member
                || node
                    .parent()
                    .is_some_and(|p| p.kind() == "shorthand_field_initializer");
            (Kind::Identifier, fixed)
        }
        kind if kind.contains("literal") || kind.contains("string") => (Kind::Literal, false),
        _ => (Kind::Other, false),
    }
}

// The grammar hides the optional separator between a repetition's closing
// parenthesis and its quantifier. Preserve that gap without hashing whitespace.
pub(super) fn separator(
    node: Node<'_>,
    source: &str,
    encoder: &TokenEncoder,
) -> Option<SourceToken> {
    if !matches!(
        node.parent()?.kind(),
        "token_repetition" | "token_repetition_pattern"
    ) {
        return None;
    }
    let previous = node.prev_sibling()?;
    let gap = &source[previous.end_byte()..node.start_byte()];
    let text = gap.trim();
    if text.is_empty() {
        return None;
    }
    let start = node.start_byte() - gap.trim_start().len();
    Some(encoder.encode(
        Kind::Other,
        text,
        start as u32,
        (start + text.len()) as u32,
        false,
    ))
}
