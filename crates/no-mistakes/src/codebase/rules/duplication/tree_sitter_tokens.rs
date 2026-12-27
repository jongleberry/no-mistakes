use super::languages::{is_comment_kind, DuplicationLanguage};
use super::tree_sitter_parser::parse_tree;
use super::{bash_tokens, rust_tokens, DuplicationLanguage::Python};
use no_mistakes_metrics::duplication::{DuplicationTokenKind, SourceToken, TokenEncoder};
use tree_sitter::Node;

/// Parses a supported tree-sitter language once and projects leaf tokens for duplication.
pub(crate) fn collect_tree_sitter_tokens(
    language: DuplicationLanguage,
    source: &str,
) -> Result<Vec<SourceToken>, String> {
    let tree = parse_tree(language, source)?;
    if no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()) {
        if language == DuplicationLanguage::Swift {
            return Err(no_mistakes_rule_kernel::syntax::SWIFT_PARSE_FAILURE.into());
        }
        let name = language.display_name();
        return Err(format!("failed to parse {name} source"));
    }

    let encoder = TokenEncoder::new(source);
    let mut tokens = Vec::new();
    let mut prev_was_member_sep = false;
    let mut cursor = tree.walk();
    // Node::parent searches from the root. Keep the visible ancestor kinds
    // as the cursor descends so Rust identifiers can inspect their context in O(1).
    let mut ancestors = Vec::new();
    let mut descending = true;

    loop {
        let node = cursor.node();
        let parent = ancestors.last().copied();
        if descending {
            let kind = node.kind();
            if language == DuplicationLanguage::Rust && rust_tokens::is_declaration(node, kind) {
                let range = node.byte_range();
                tokens.push(encoder.boundary(range.start as u32, range.end as u32));
                prev_was_member_sep = false;
                descending = false;
                continue;
            }
            if is_comment_kind(kind) {
                descending = false;
                continue;
            }
            if node.child_count() == 0
                || (language == DuplicationLanguage::Rust && kind == "raw_string_literal")
            {
                let range = node.byte_range();
                if range.start < range.end {
                    if let Some(text) = source.get(range.start..range.end) {
                        if language == DuplicationLanguage::Rust && matches!(text, "*" | "+" | "?")
                        {
                            tokens.extend(rust_tokens::separator(node, parent, source, &encoder));
                        }
                        let (kind, fixed) =
                            classify_leaf(language, node, parent, text, prev_was_member_sep);
                        tokens.push(encoder.encode(
                            kind,
                            text,
                            range.start as u32,
                            range.end as u32,
                            fixed,
                        ));
                        prev_was_member_sep = is_member_separator(text, language);
                    }
                }
                descending = false;
            } else if cursor.goto_first_child() {
                ancestors.push(kind);
                continue;
            } else {
                descending = false;
            }
        }
        if language == DuplicationLanguage::Bash {
            if let Some(separator) = bash_tokens::command_separator(node, parent, source, &encoder)
            {
                tokens.push(separator);
                prev_was_member_sep = false;
            }
        }
        if cursor.goto_next_sibling() {
            descending = true;
        } else if !cursor.goto_parent() {
            break;
        } else {
            ancestors.pop();
        }
    }
    Ok(tokens)
}

fn is_member_separator(text: &str, language: DuplicationLanguage) -> bool {
    matches!(text, "." | "?." | "&." | "?->" | "::")
        || (language != DuplicationLanguage::Rust && text == "->")
        || (language == DuplicationLanguage::Dart && matches!(text, ".." | "?.."))
}

fn classify_leaf(
    language: DuplicationLanguage,
    node: Node<'_>,
    parent: Option<&str>,
    text: &str,
    prev_was_member_sep: bool,
) -> (DuplicationTokenKind, bool) {
    if !node.is_named() {
        let kind = if text.chars().all(|ch| ch.is_ascii_alphabetic() || ch == '_') {
            DuplicationTokenKind::Keyword
        } else {
            DuplicationTokenKind::Other
        };
        return (kind, false);
    }
    if language == DuplicationLanguage::Rust {
        return rust_tokens::classify(node, parent, text, prev_was_member_sep);
    }
    if is_renamable_identifier(language, node) {
        let fixed = prev_was_member_sep || is_fixed_member_context(node);
        return (DuplicationTokenKind::Identifier, fixed);
    }
    let kind = if node.kind().contains("literal")
        || node.kind().contains("string")
        || node.kind().contains("number")
        || node.kind().contains("integer")
        || node.kind().contains("float")
        || node.kind().contains("atom")
        || node.kind().contains("boolean")
    {
        DuplicationTokenKind::Literal
    } else {
        DuplicationTokenKind::Other
    };
    (kind, false)
}

fn is_renamable_identifier(language: DuplicationLanguage, node: Node<'_>) -> bool {
    let kind = node.kind();
    match language {
        DuplicationLanguage::Go | DuplicationLanguage::Java => {
            matches!(kind, "identifier" | "type_identifier")
        }
        DuplicationLanguage::Kotlin => matches!(kind, "identifier" | "simple_identifier"),
        DuplicationLanguage::CSharp | DuplicationLanguage::Dart => kind == "identifier",
        DuplicationLanguage::Swift => {
            matches!(kind, "simple_identifier" | "type_identifier" | "identifier")
        }
        DuplicationLanguage::Ruby => matches!(
            kind,
            "identifier" | "constant" | "instance_variable" | "class_variable" | "global_variable"
        ),
        DuplicationLanguage::Php => kind == "name",
        DuplicationLanguage::Elixir => matches!(kind, "identifier" | "alias"),
        DuplicationLanguage::Bash => {
            kind == "variable_name"
                || (kind == "word"
                    && node.parent().is_some_and(|parent| {
                        parent.kind() == "function_definition"
                            && parent.child_by_field_name("name") == Some(node)
                    }))
        }
        DuplicationLanguage::Rust | DuplicationLanguage::JsTs | Python => false,
    }
}

fn is_fixed_member_context(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let parent_kind = parent.kind();
    if matches!(
        parent_kind,
        "label"
            | "name_colon"
            | "argument_label"
            | "member_access_expression"
            | "navigation_suffix"
            | "field_expression"
            | "selector_expression"
    ) {
        return parent.child(0) != Some(node)
            || matches!(parent_kind, "label" | "name_colon" | "argument_label");
    }
    if parent_kind == "literal_element"
        && parent.parent().is_some_and(|gp| {
            gp.kind() == "keyed_element" && gp.child_by_field_name("key") == Some(parent)
        })
    {
        return true;
    }
    if matches!(
        parent_kind,
        "keyed_element" | "pair" | "element_value_pair" | "named_argument" | "value_argument"
    ) {
        return node
            .next_sibling()
            .is_some_and(|next| matches!(next.kind(), ":" | "="));
    }
    false
}
