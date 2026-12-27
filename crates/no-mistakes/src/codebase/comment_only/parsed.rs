//! Comment detection for languages that have a parser in this crate. A source
//! the parser rejects has content, so it is never reported as comments only.

/// Rust allows nested comments. Its lexer also distinguishes a script's
/// shebang from an inner attribute such as `#![forbid(unsafe_code)]`.
pub(super) fn has_real_content_rust(content: &str) -> bool {
    use ra_ap_rustc_lexer::{strip_shebang, tokenize, FrontmatterAllowed, TokenKind};
    let start = strip_shebang(content).unwrap_or_default();
    tokenize(&content[start..], FrontmatterAllowed::No).any(|token| {
        !matches!(
            token.kind,
            TokenKind::Whitespace
                | TokenKind::LineComment { doc_style: None }
                | TokenKind::BlockComment {
                    terminated: true,
                    doc_style: None,
                }
        )
    })
}

/// Python: comments are not syntax, so a module with no statements holds none.
/// A docstring is a statement.
pub(super) fn has_real_content_python(content: &str) -> bool {
    ruff_python_parser::parse_module(content)
        .map_or(true, |parsed| !parsed.into_syntax().body.is_empty())
}

/// Shell: a script whose only nodes are comments (a shebang is one).
pub(super) fn has_real_content_shell(content: &str) -> bool {
    // The grammar treats a carriage return as a word, not as a line ending.
    let content = content.replace("\r\n", "\n");
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("the bash grammar matches the tree-sitter runtime");
    let Some(tree) = parser.parse(&content, None) else {
        return true;
    };
    let root = tree.root_node();
    let mut cursor = root.walk();
    let only_comments = root
        .named_children(&mut cursor)
        .all(|node| node.kind() == "comment");
    root.has_error() || !only_comments
}

/// YAML: a stream of comments has no document. An explicit `null` or `---`
/// starts one.
pub(super) fn has_real_content_yaml(content: &str) -> bool {
    use granit_parser::{Event, Parser};
    let options = granit_parser::options! { emit_comments: false };
    Parser::new_from_str_with_options(content, options).any(|event| {
        !matches!(
            event,
            Ok((Event::StreamStart { .. } | Event::StreamEnd { .. }, _))
        )
    })
}
