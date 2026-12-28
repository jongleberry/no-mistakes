use super::super::{make_finding, AllowKind};
use super::Raw;
use crate::test_no_duplicate_bodies::native::swift::direct_attributes;
use tree_sitter::Node;

/// Reports disabling traits, and returns whether the function is a `@Test`.
pub(super) fn scan_swift_testing_attrs(
    node: Node<'_>,
    display: &str,
    source: &str,
    out: &mut Raw,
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

pub(super) fn scan_xctest_skips(body: Node<'_>, display: &str, source: &str, out: &mut Raw) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "call_expression" {
            if let Some(callee) = node.named_child(0) {
                // Reject fake member calls like `FakeSkipper.XCTSkip()`.
                if callee.kind() == "simple_identifier" {
                    let name = source.get(callee.byte_range()).unwrap_or("").trim();
                    let kind = match name {
                        "XCTSkip" => Some(super::super::guarded_skip(node)),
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
