use super::{make_finding, AllowKind};
use crate::test_no_duplicate_bodies::native::swift::{direct_attributes, inherits_xctest};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::syntax::{has_syntax_error, SWIFT_PARSE_FAILURE};
use tree_sitter::{Node, Parser};

pub(super) fn scan(display: &str, source: &str) -> Result<Vec<(AllowKind, RuleFinding)>, String> {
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
    let mut out = Vec::new();
    walk(tree.root_node(), display, source, false, &mut out);
    Ok(out)
}

fn walk(
    node: Node<'_>,
    display: &str,
    source: &str,
    in_xctest: bool,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) {
    match node.kind() {
        "class_declaration" | "struct_declaration" => {
            scan_swift_testing_attrs(node, display, source, out);
            let inherits_test_case = inherits_xctest(node, source);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, display, source, inherits_test_case, out);
            }
            return;
        }
        "function_declaration" => {
            let has_test_attr = scan_swift_testing_attrs(node, display, source, out);
            let name = node
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
                .unwrap_or("")
                .trim_matches('`');
            let is_xctest_fn = in_xctest
                && (name.starts_with("test") || matches!(name, "setUp" | "setUpWithError"));
            if has_test_attr || is_xctest_fn {
                if let Some(body) = node.child_by_field_name("body") {
                    scan_xctest_skips(body, display, source, out);
                }
            }
            return;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, display, source, in_xctest, out);
    }
}

fn scan_swift_testing_attrs(
    node: Node<'_>,
    display: &str,
    source: &str,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) -> bool {
    let mut found_test = false;
    for attr in direct_attributes(node) {
        let name = attr
            .named_child(0)
            .and_then(|t| source.get(t.byte_range()))
            .unwrap_or("");
        let short = name.rsplit('.').next().unwrap_or(name).trim();
        if !matches!(short, "Test" | "Suite") {
            continue;
        }
        if short == "Test" {
            found_test = true;
        }
        let text = source.get(attr.byte_range()).unwrap_or("");
        let line = attr.start_position().row + 1;
        if text.contains(".disabled(") || text.contains("Trait.disabled(") {
            let kind = if text.contains("if:") {
                AllowKind::Conditional
            } else {
                AllowKind::Disabled
            };
            out.push(make_finding(
                display,
                line,
                kind,
                format!("Swift Testing `@{short}` uses `.disabled(...)`."),
            ));
        } else if text.contains(".enabled(if:") || text.contains("Trait.enabled(if:") {
            out.push(make_finding(
                display,
                line,
                AllowKind::Conditional,
                format!("Swift Testing `@{short}` conditionally skips via `.enabled(if: ...)`."),
            ));
        }
    }
    found_test
}

fn scan_xctest_skips(
    body: Node<'_>,
    display: &str,
    source: &str,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "call_expression" {
            if let Some(callee) = node.named_child(0) {
                // Reject fake member calls like `FakeSkipper.XCTSkip()`.
                if callee.kind() == "simple_identifier" {
                    let name = source.get(callee.byte_range()).unwrap_or("").trim();
                    let kind = match name {
                        "XCTSkip" => Some(AllowKind::guarded_skip(node)),
                        "XCTSkipIf" | "XCTSkipUnless" => Some(AllowKind::Conditional),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        out.push(make_finding(
                            display,
                            node.start_position().row + 1,
                            kind,
                            format!("XCTest `{name}(...)` skips test execution."),
                        ));
                    }
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
}
