mod filters;

use tree_sitter::{Node, Parser};

// Only a complete parse can establish the absence of a runnable declaration.
pub(super) fn collect(source: &str, file: &mut super::SwiftFileFacts, test_target: bool) -> bool {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return false;
    };
    let mut support = test_target && !tree.root_node().has_error();
    if test_target && !support {
        file.filter_blocker = Some("Incomplete Swift syntax tree");
    }
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "typealias_declaration" {
            if let Some(name) = node.child_by_field_name("name") {
                file.aliases
                    .push(source[name.byte_range()].trim_matches('`').to_owned());
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
        if !test_target {
            continue;
        }
        let runnable = is_test_declaration(node, source, &mut file.result_names);
        filters::record(file, node, source, runnable);
        support &= !runnable;
        // Unqualified helper calls have neither a leading dot nor a type's
        // capital letter. Keep walking after the first test declaration.
        if node.kind() == "call_expression" {
            if let Some(callee) = node
                .named_child(0)
                .filter(|n| n.kind() == "simple_identifier")
            {
                file.helper_calls
                    .push(source[callee.byte_range()].to_owned());
            }
        }
    }
    file.helper_calls.sort();
    file.helper_calls.dedup();
    support
}

fn is_test_declaration(node: Node<'_>, source: &str, results: &mut Vec<String>) -> bool {
    let attribute = match node.kind() {
        "function_declaration" if possible_extension_test(node, source, results) => return true,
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
fn possible_extension_test(node: Node<'_>, source: &str, results: &mut Vec<String>) -> bool {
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
            _ if result && clearly_non_void(child, source, results) => return false,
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

fn clearly_non_void(ty: Node<'_>, source: &str, results: &mut Vec<String>) -> bool {
    match ty.kind() {
        "array_type" | "dictionary_type" | "optional_type" | "!" | "function_type" | "metatype"
        | "existential_type" => true,
        "tuple_type" => {
            let mut cursor = ty.walk();
            let mut elements = ty.children_by_field_name("element", &mut cursor);
            elements.nth(1).is_some()
        }
        "user_type" => {
            let name = &source[ty.byte_range()];
            if name.ends_with(".Type") {
                return true;
            }
            let scalar = name.strip_prefix("Swift.").unwrap_or(name);
            if ![
                "String",
                "Character",
                "Bool",
                "Int",
                "UInt",
                "Double",
                "Float",
                "Int8",
                "Int16",
                "Int32",
                "Int64",
                "UInt8",
                "UInt16",
                "UInt32",
                "UInt64",
            ]
            .contains(&scalar)
            {
                return false;
            }
            // A bare expression can be discarded in a Void method. Check
            // the binding after all target members have been parsed.
            results.push(if scalar == name { name } else { "Swift" }.to_owned());
            true
        }
        _ => false,
    }
}
