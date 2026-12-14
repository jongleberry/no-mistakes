use tree_sitter::{Node, Parser};

// Only a complete parse can establish the absence of a runnable declaration.
pub(super) fn collect(source: &str, references: &mut Vec<String>) -> bool {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return false;
    };
    let mut support = !tree.root_node().has_error();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        support &= !is_test_declaration(node, source);
        // Unqualified helper calls have neither a leading dot nor a type's
        // capital letter. Keep walking after the first test declaration.
        if node.kind() == "call_expression" {
            if let Some(callee) = node
                .named_child(0)
                .filter(|n| n.kind() == "simple_identifier")
            {
                references.push(source[callee.byte_range()].to_owned());
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    references.sort();
    references.dedup();
    support
}

fn is_test_declaration(node: Node<'_>, source: &str) -> bool {
    let attribute = match node.kind() {
        "function_declaration" if possible_extension_test(node, source) => return true,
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

// The XCTestCase declaration may live in a different file. Keep possible
// extension tests unmarked when this parse cannot establish the base class.
fn possible_extension_test(node: Node<'_>, source: &str) -> bool {
    let Some(owner) = node.parent().and_then(|body| body.parent()) else {
        return false;
    };
    if owner
        .child_by_field_name("declaration_kind")
        .is_none_or(|kind| kind.kind() != "extension")
        || node
            .child_by_field_name("name")
            .is_none_or(|name| !source[name.byte_range()].starts_with("test"))
    {
        return false;
    }
    let mut cursor = node.walk();
    // Swift's grammar also exposes class as a bare token and can label
    // the result type as another name. Inspect direct children after ->.
    let mut result = false;
    for child in node.children(&mut cursor) {
        match child.kind() {
            "parameter" | "class" | "static" => return false,
            "modifiers" if type_method(child, source) => return false,
            "->" => result = true,
            _ if result && clearly_non_void(child, node, source) => return false,
            _ => {}
        }
    }
    true
}

fn type_method(node: Node<'_>, source: &str) -> bool {
    let mut cursor = node.walk();
    let mut modifiers = node.named_children(&mut cursor);
    modifiers.any(|modifier| {
        modifier.kind() == "property_modifier"
            && matches!(&source[modifier.byte_range()], "static" | "class")
    })
}

fn clearly_non_void(ty: Node<'_>, method: Node<'_>, source: &str) -> bool {
    match ty.kind() {
        "array_type" | "dictionary_type" | "optional_type" | "!" | "function_type" | "metatype"
        | "existential_type" => true,
        "tuple_type" => {
            let mut cursor = ty.walk();
            let mut elements = ty.children_by_field_name("element", &mut cursor);
            elements.nth(1).is_some()
        }
        // Even Int can alias Void in another file. A literal result proves
        // this method produces a value without resolving the named type.
        "user_type" => source[ty.byte_range()].ends_with(".Type") || literal_result(method),
        _ => false,
    }
}

fn literal_result(method: Node<'_>) -> bool {
    let Some(body) = method.child_by_field_name("body") else {
        return false;
    };
    let Some(statements) = body.named_child(0).filter(|n| n.kind() == "statements") else {
        return false;
    };
    let Some(expression) = statements
        .named_child(0)
        .filter(|_| statements.named_child_count() == 1)
    else {
        return false;
    };
    let value = if expression.kind() == "control_transfer_statement"
        && expression
            .child(0)
            .is_some_and(|keyword| keyword.kind() == "return")
    {
        expression.child_by_field_name("result")
    } else {
        Some(expression)
    };
    value.is_some_and(|node| {
        matches!(
            node.kind(),
            "line_string_literal"
                | "multi_line_string_literal"
                | "integer_literal"
                | "real_literal"
                | "boolean_literal"
                | "array_literal"
                | "dictionary_literal"
        )
    })
}
