use tree_sitter::{Language, Parser};

fn mask(source: &str, language: Language, literal_kinds: &[&str]) -> String {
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
        if literal_kinds.contains(&node.kind()) {
            for byte in &mut code[node.byte_range()] {
                if !matches!(*byte, b'\n' | b'\r') {
                    *byte = b' ';
                }
            }
        } else {
            let mut cursor = node.walk();
            pending.extend(node.named_children(&mut cursor));
        }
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
    )
}
