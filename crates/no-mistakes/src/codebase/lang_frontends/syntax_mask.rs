use proc_macro2::{TokenStream, TokenTree};
use tree_sitter::{Language, Parser};

fn mask(
    source: &str,
    language: Language,
    literal_kinds: &[&str],
    preserve_interpolation: bool,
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
        pending.extend(node.named_children(&mut cursor));
    }
    String::from_utf8(code).expect("Syntax mask preserves UTF-8")
}

pub(super) fn ruby(source: &str) -> String {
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
    )
}

pub(super) fn rust(source: &str) -> String {
    let Ok(tokens) = source.parse::<TokenStream>() else {
        let text = super::strip::strip_comments_keep_strings_rust(source);
        return super::strip::mask_strings(&super::mask_rust_lifetimes(&text));
    };
    let mut code = source.as_bytes().to_vec();
    mask_rust_tokens(tokens, &mut code);
    let code = String::from_utf8(code).expect("Rust mask preserves UTF-8");
    super::strip::strip_comments_keep_strings_rust(&code)
}

fn mask_rust_tokens(tokens: TokenStream, code: &mut [u8]) {
    for token in tokens {
        match token {
            TokenTree::Literal(literal) => blank(&mut code[literal.span().byte_range()]),
            TokenTree::Group(group) => mask_rust_tokens(group.stream(), code),
            _ => {}
        }
    }
}

fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}
