use tree_sitter::Parser;

pub(super) fn mask(source: &str) -> String {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_ruby::LANGUAGE.into())
        .expect("compatible Ruby grammar");
    let Some(tree) = parser.parse(source, None) else {
        return super::super::strip::mask_strings(source);
    };

    let mut code = source.as_bytes().to_vec();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "comment" | "string" | "string_array" | "heredoc_body" | "subshell" | "regex" => {
                for byte in &mut code[node.byte_range()] {
                    if !matches!(*byte, b'\n' | b'\r') {
                        *byte = b' ';
                    }
                }
            }
            _ => {
                let mut cursor = node.walk();
                pending.extend(node.named_children(&mut cursor));
            }
        }
    }
    String::from_utf8(code).expect("Ruby mask preserves UTF-8")
}
