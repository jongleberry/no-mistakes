use super::csharp_attrs::{has_skip_arg, is_ignore_attr, is_test_attr};
use super::{make_finding, AllowKind};
use crate::test_no_duplicate_bodies::native::CsharpUsings;
use no_mistakes_rule_kernel::finding::RuleFinding;
use tree_sitter::Node;

pub(super) fn scan(display: &str, source: &str) -> Result<Vec<(AllowKind, RuleFinding)>, String> {
    let conditional = no_mistakes_csharp::analyze(source);
    let tree = no_mistakes_csharp::parse_conditional(&conditional)
        .ok_or_else(|| "failed to parse C# file".to_string())?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid C# syntax tree".to_string());
    }
    let mut usings = CsharpUsings::default();
    let mut out = Vec::new();
    walk(
        tree.root_node(),
        display,
        source,
        &conditional,
        &mut usings,
        &mut out,
    );
    Ok(out)
}

fn walk(
    node: Node<'_>,
    display: &str,
    source: &str,
    conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    usings: &mut CsharpUsings,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) {
    let mark = usings.enter_if_scope(node, source, conditional);
    match node.kind() {
        "class_declaration" => {
            scan_attrs(node, display, source, usings, false, out);
        }
        "method_declaration" => {
            if scan_attrs(node, display, source, usings, true, out) {
                if let Some(body) = node.child_by_field_name("body") {
                    scan_body_skips(body, display, source, out);
                }
            }
            usings.leave_if_scope(mark);
            return;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, display, source, conditional, usings, out);
    }
    usings.leave_if_scope(mark);
}

fn scan_attrs(
    node: Node<'_>,
    display: &str,
    source: &str,
    usings: &CsharpUsings,
    is_method: bool,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) -> bool {
    let mut is_test = false;
    let mut cursor = node.walk();
    for list in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "attribute_list")
    {
        let mut inner = list.walk();
        for attr in list
            .named_children(&mut inner)
            .filter(|n| n.kind() == "attribute")
        {
            let Some(raw) = attr
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
            else {
                continue;
            };
            let line = attr.start_position().row + 1;
            let mut reported = false;
            for target in &usings.resolve_attr(raw) {
                let t = target.as_str();
                if is_test_attr(t) {
                    is_test = true;
                }
                if reported {
                    continue;
                }
                if is_ignore_attr(t) {
                    reported = true;
                    out.push(make_finding(
                        display,
                        line,
                        AllowKind::Ignore,
                        format!("C# test attribute `{raw}` disables test execution."),
                    ));
                } else if is_method && has_skip_arg(attr, source, t) {
                    reported = true;
                    out.push(make_finding(
                        display,
                        line,
                        AllowKind::Skip,
                        format!("C# test attribute `{raw}` skips test execution."),
                    ));
                }
            }
        }
    }
    is_test
}

fn scan_body_skips(
    body: Node<'_>,
    display: &str,
    source: &str,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "invocation_expression" {
            if let Some(func) = node.child_by_field_name("function") {
                let text = source.get(func.byte_range()).unwrap_or("").trim();
                let short = text.strip_prefix("global::").unwrap_or(text);
                if matches!(
                    short,
                    "Assert.Ignore"
                        | "NUnit.Framework.Assert.Ignore"
                        | "Assume.That"
                        | "NUnit.Framework.Assume.That"
                        | "Assert.Inconclusive"
                        | "Microsoft.VisualStudio.TestTools.UnitTesting.Assert.Inconclusive"
                ) {
                    out.push(make_finding(
                        display,
                        node.start_position().row + 1,
                        if short.ends_with("Assume.That") {
                            AllowKind::Conditional
                        } else {
                            AllowKind::guarded_skip(node)
                        },
                        format!("`{short}(...)` skips or marks the test inconclusive."),
                    ));
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
}
