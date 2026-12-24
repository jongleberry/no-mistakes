use super::super::extract::TestBody;
use super::push_block_body;
use no_mistakes_rule_kernel::syntax::{has_syntax_error, SWIFT_PARSE_FAILURE};
use tree_sitter::{Node, Parser};

pub(super) fn collect(source: &str) -> Result<Vec<TestBody>, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "failed to parse Swift file".to_string())?;
    if has_syntax_error(tree.root_node()) {
        return Err(SWIFT_PARSE_FAILURE.to_string());
    }
    let mut tests = Vec::new();
    walk(tree.root_node(), source, None, false, &mut tests);
    Ok(tests)
}

fn walk(
    node: Node<'_>,
    source: &str,
    suite: Option<u32>,
    in_xctest: bool,
    out: &mut Vec<TestBody>,
) {
    match node.kind() {
        "class_declaration" | "struct_declaration" => {
            let class_suite = Some(node.start_byte() as u32);
            let inherits_test_case = inherits_xctest(node, source);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, source, class_suite, inherits_test_case, out);
            }
        }
        "function_declaration" => {
            if is_non_parameterized_swift_test(node, source, in_xctest) {
                push_block_body(node, source, suite, out);
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, source, suite, in_xctest, out);
            }
        }
    }
}

pub(crate) fn inherits_xctest(node: Node<'_>, source: &str) -> bool {
    let mut cursor = node.walk();
    let found = node.named_children(&mut cursor).any(|child| {
        child.kind() == "inheritance_specifier"
            && child
                .child_by_field_name("inherits_from")
                .and_then(|n| source.get(n.byte_range()))
                .is_some_and(|text| {
                    text.trim()
                        .rsplit('.')
                        .next()
                        .is_some_and(|last| last.trim() == "XCTestCase")
                })
    });
    found
}

fn is_non_parameterized_swift_test(node: Node<'_>, source: &str, in_xctest: bool) -> bool {
    let mut has_swift_test = false;
    let mut parameterized = false;
    for attr in direct_attributes(node) {
        let name = attr
            .named_child(0)
            .and_then(|t| source.get(t.byte_range()))
            .unwrap_or("");
        let short = name.rsplit('.').next().unwrap_or(name).trim();
        if short == "Test" {
            has_swift_test = true;
            let text = source.get(attr.byte_range()).unwrap_or("");
            if text.contains("arguments:") {
                parameterized = true;
            }
        }
    }
    if has_swift_test {
        return !parameterized;
    }
    if !in_xctest {
        return false;
    }
    let Some(name) = node
        .child_by_field_name("name")
        .and_then(|n| source.get(n.byte_range()))
    else {
        return false;
    };
    if !name.trim_matches('`').starts_with("test") {
        return false;
    }
    let mut cursor = node.walk();
    let has_param = node
        .named_children(&mut cursor)
        .any(|c| c.kind() == "parameter");
    !has_param
}

pub(crate) fn direct_attributes(node: Node<'_>) -> Vec<Node<'_>> {
    let mut attrs = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "attribute" {
            attrs.push(child);
        } else if child.kind() == "modifiers" {
            let mut inner = child.walk();
            attrs.extend(
                child
                    .named_children(&mut inner)
                    .filter(|n| n.kind() == "attribute"),
            );
        }
    }
    attrs
}
