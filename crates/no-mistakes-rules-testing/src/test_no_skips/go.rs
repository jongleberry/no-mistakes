use super::{make_finding, AllowKind};
use crate::test_no_duplicate_bodies::native::go::{parse_go_test_file, testing_t_param};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use tree_sitter::Node;

pub(super) fn scan(display: &str, source: &str) -> Result<Vec<(AllowKind, RuleFinding)>, String> {
    let (tree, aliases) = parse_go_test_file(source)?;
    if aliases.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut cursor = tree.root_node().walk();
    for child in tree.root_node().named_children(&mut cursor) {
        if child.kind() != "function_declaration" {
            continue;
        }
        let name = child
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            .unwrap_or("");
        if !(name.starts_with("Test") || name.starts_with("Benchmark") || name.starts_with("Fuzz"))
        {
            continue;
        }
        let Some(t_param) = testing_t_param(child, source, &aliases) else {
            continue;
        };
        let Some(body) = child.child_by_field_name("body") else {
            continue;
        };
        let mut t_names = HashSet::new();
        t_names.insert(t_param);
        scan_body(
            body,
            display,
            source,
            &aliases,
            &mut t_names,
            false,
            &mut out,
        );
    }
    Ok(out)
}

fn scan_body(
    node: Node<'_>,
    display: &str,
    source: &str,
    aliases: &HashSet<String>,
    t_names: &mut HashSet<String>,
    conditional: bool,
    out: &mut Vec<(AllowKind, RuleFinding)>,
) {
    let next_cond = conditional
        || matches!(
            node.kind(),
            "if_statement" | "expression_switch_statement" | "type_switch_statement"
        );
    match node.kind() {
        "short_var_declaration" | "assignment_statement" => {
            if let (Some(left), Some(right)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) {
                if let (Some(lhs), Some(rhs)) = (left.named_child(0), right.named_child(0)) {
                    let rhs_text = source.get(rhs.byte_range()).unwrap_or("").trim();
                    let lhs_text = source.get(lhs.byte_range()).unwrap_or("").trim();
                    if lhs.kind() == "identifier" {
                        if t_names.contains(rhs_text) {
                            t_names.insert(lhs_text.to_string());
                        } else {
                            t_names.remove(lhs_text);
                        }
                    }
                }
            }
        }
        "call_expression" => {
            if let Some(func) = node.child_by_field_name("function") {
                if func.kind() == "selector_expression" {
                    let recv = func
                        .child_by_field_name("operand")
                        .and_then(|n| source.get(n.byte_range()))
                        .unwrap_or("")
                        .trim();
                    let field = func
                        .child_by_field_name("field")
                        .and_then(|n| source.get(n.byte_range()))
                        .unwrap_or("")
                        .trim();
                    if t_names.contains(recv) {
                        if matches!(field, "Skip" | "Skipf" | "SkipNow") {
                            let kind = if conditional {
                                AllowKind::Conditional
                            } else {
                                AllowKind::Skip
                            };
                            out.push(make_finding(
                                display,
                                node.start_position().row + 1,
                                kind,
                                format!("Go test call `{recv}.{field}(...)` skips test execution."),
                            ));
                        } else if matches!(field, "Run" | "Fuzz") {
                            if let Some(args) = node.child_by_field_name("arguments") {
                                if let Some(cb) = args
                                    .named_child(u32::from(field == "Run"))
                                    .filter(|n| n.kind() == "func_literal")
                                {
                                    if let Some(cb_body) = cb.child_by_field_name("body") {
                                        let mut sub_names = t_names.clone();
                                        if let Some(st) = testing_t_param(cb, source, aliases) {
                                            sub_names.insert(st);
                                        }
                                        scan_body(
                                            cb_body,
                                            display,
                                            source,
                                            aliases,
                                            &mut sub_names,
                                            false,
                                            out,
                                        );
                                    }
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(
            child.kind(),
            "block"
                | "if_statement"
                | "for_statement"
                | "expression_switch_statement"
                | "type_switch_statement"
                | "select_statement"
                | "expression_case"
                | "default_case"
                | "type_case"
                | "communication_case"
        ) {
            let mut scoped = t_names.clone();
            scan_body(child, display, source, aliases, &mut scoped, next_cond, out);
        } else {
            scan_body(child, display, source, aliases, t_names, next_cond, out);
        }
    }
}
