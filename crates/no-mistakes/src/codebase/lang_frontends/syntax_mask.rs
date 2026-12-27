use ra_ap_rustc_lexer::{strip_shebang, tokenize, FrontmatterAllowed, TokenKind};
use tree_sitter::{Language, Parser};

fn mask(
    source: &str,
    language: Language,
    literal_kinds: &[&str],
    preserve_interpolation: bool,
    mut visit: impl FnMut(tree_sitter::Node<'_>),
) -> String {
    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .expect("compatible source grammar");
    let tree = parser
        .parse(source, None)
        .expect("source parse is not cancelled");

    let mut code = source.as_bytes().to_vec();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        visit(node);
        let range = node.byte_range();
        if literal_kinds.contains(&node.kind()) {
            blank(&mut code[range]);
            if !preserve_interpolation {
                continue;
            }
        } else if preserve_interpolation && node.kind() == "interpolation" {
            code[range.clone()].copy_from_slice(&source.as_bytes()[range]);
        }
        let mut cursor = node.walk();
        // The visitor records Ruby mixins in execution order. Reverse only
        // the newly pushed siblings so the first one is popped first.
        let start = pending.len();
        pending.extend(node.named_children(&mut cursor));
        pending[start..].reverse();
    }
    String::from_utf8(code).expect("Syntax mask preserves UTF-8")
}

pub(super) fn ruby(source: &str, visit: impl FnMut(tree_sitter::Node<'_>)) -> String {
    mask(
        source,
        tree_sitter_ruby::LANGUAGE.into(),
        &[
            "comment",
            "string",
            "string_array",
            "heredoc_body",
            "subshell",
            "regex",
            "delimited_symbol",
            "symbol_array",
        ],
        true,
        visit,
    )
}

pub(super) fn php(source: &str) -> String {
    mask(
        source,
        tree_sitter_php::LANGUAGE_PHP.into(),
        &[
            "comment",
            "string",
            "encapsed_string",
            "heredoc",
            "nowdoc",
            "shell_command_expression",
            "text",
        ],
        false,
        |_| {},
    )
}

pub(super) fn rust(source: &str) -> String {
    let mut code = source.as_bytes().to_vec();
    let mut start = strip_shebang(source).unwrap_or_default();
    blank(&mut code[..start]);
    for token in tokenize(&source[start..], FrontmatterAllowed::Yes) {
        let end = start + token.len as usize;
        if matches!(
            token.kind,
            TokenKind::LineComment { .. }
                | TokenKind::BlockComment { .. }
                | TokenKind::Frontmatter { .. }
                | TokenKind::Literal { .. }
        ) {
            blank(&mut code[start..end]);
        }
        start = end;
    }
    String::from_utf8(code).expect("Rust mask preserves UTF-8")
}

fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}
