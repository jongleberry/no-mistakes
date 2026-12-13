use tree_sitter::{Node, Parser};

// Only a complete parse can establish the absence of a runnable declaration.
pub(super) fn is_support(source: &str) -> bool {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return false;
    };
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if is_test_declaration(node, source) {
            return false;
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    !tree.root_node().has_error()
}

fn is_test_declaration(node: Node<'_>, source: &str) -> bool {
    let attribute = match node.kind() {
        "function_declaration" => "Test",
        "class_declaration" => "Suite",
        _ => return false,
    };
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "inheritance_specifier"
                if node
                    .child_by_field_name("declaration_kind")
                    .is_some_and(|kind| kind.kind() == "class") =>
            {
                if child
                    .child_by_field_name("inherits_from")
                    .is_some_and(|base| named(base, source, "XCTestCase"))
                {
                    return true;
                }
            }
            "modifiers" => {
                let mut modifiers = child.walk();
                if child
                    .named_children(&mut modifiers)
                    .any(|item| annotated(item, source, attribute))
                {
                    return true;
                }
            }
            "attribute" if annotated(child, source, attribute) => return true,
            _ => {}
        }
    }
    false
}

fn annotated(node: Node<'_>, source: &str, name: &str) -> bool {
    node.kind() == "attribute"
        && node
            .named_child(0)
            .is_some_and(|ty| named(ty, source, name))
}

fn named(node: Node<'_>, source: &str, name: &str) -> bool {
    source[node.byte_range()]
        .rsplit('.')
        .next()
        .is_some_and(|last| last.trim() == name)
}
