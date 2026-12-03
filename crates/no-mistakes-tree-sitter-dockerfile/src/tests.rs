use super::LANGUAGE;
use tree_sitter::Parser;

#[test]
fn parses_multistage_dockerfile_instructions() {
    let mut parser = Parser::new();
    parser
        .set_language(&LANGUAGE.into())
        .expect("load dockerfile grammar");

    let source = include_str!("../fixtures/Dockerfile.multistage");
    let tree = parser.parse(source, None).expect("parse dockerfile");
    let root = tree.root_node();
    assert!(
        !root.has_error(),
        "unexpected parse error: {}",
        root.to_sexp()
    );

    let mut kinds = Vec::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        kinds.push(child.kind());
    }
    assert_eq!(
        kinds,
        vec![
            "arg_instruction",
            "from_instruction",
            "copy_instruction",
            "from_instruction",
            "copy_instruction",
        ]
    );
}
