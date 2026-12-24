use super::swift_eval::{eval_expr, first_arg_value};
use super::{finding, unanalyzable, PathKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashMap;
use tree_sitter::{Node, Parser};

pub(super) fn scan(
    display: &str,
    source: &str,
    dirs: &[&str],
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (
            Vec::new(),
            vec![unanalyzable(
                display,
                1,
                "failed to parse Swift file".into(),
            )],
        );
    };
    if tree.root_node().has_error() {
        return (
            Vec::new(),
            vec![unanalyzable(
                display,
                1,
                "incomplete or invalid Swift syntax tree".into(),
            )],
        );
    }
    if !imports_foundation(tree.root_node(), source) {
        return (Vec::new(), Vec::new());
    }
    let helpers = collect_helpers(tree.root_node(), source, dirs);
    let mut findings = Vec::new();
    let mut locals = HashMap::new();
    visit(
        tree.root_node(),
        display,
        source,
        dirs,
        &helpers,
        &mut locals,
        &mut findings,
    );
    (findings, Vec::new())
}

fn imports_foundation(root: Node<'_>, source: &str) -> bool {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_declaration"
            && source.get(node.byte_range()).is_some_and(names_foundation)
        {
            return true;
        }
        let mut c = node.walk();
        stack.extend(node.named_children(&mut c));
    }
    false
}

/// `XCTest` exports Foundation, so a test file can use `FileManager` with it alone.
fn names_foundation(import: &str) -> bool {
    import.contains("Foundation")
        || import
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "XCTest")
}

fn collect_helpers(root: Node<'_>, source: &str, dirs: &[&str]) -> HashMap<String, PathKind> {
    let mut map = HashMap::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "function_declaration" {
            let name = node
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
                .unwrap_or("")
                .trim();
            if let Some(body) = node.child_by_field_name("body") {
                let mut locals = super::swift_eval::parameter_bindings(node, source);
                let mut ret = None;
                let mut c = body.walk();
                let container = body
                    .named_children(&mut c)
                    .find(|n| n.kind() == "statements")
                    .unwrap_or(body);
                let mut sc = container.walk();
                for stmt in container.named_children(&mut sc) {
                    if stmt.kind() == "property_declaration" {
                        bind_prop(stmt, source, dirs, &map, &mut locals);
                    } else if stmt.kind() == "control_transfer_statement" {
                        if let Some(expr) = stmt.named_child(0) {
                            ret = Some(eval_expr(expr, source, dirs, &map, &locals));
                        }
                    }
                }
                if let Some(r) = ret {
                    map.insert(name.to_string(), r);
                }
            }
        }
        let mut c = node.walk();
        stack.extend(node.named_children(&mut c));
    }
    map
}

fn visit(
    node: Node<'_>,
    display: &str,
    source: &str,
    dirs: &[&str],
    helpers: &HashMap<String, PathKind>,
    locals: &mut HashMap<String, PathKind>,
    findings: &mut Vec<RuleFinding>,
) {
    match node.kind() {
        "assignment" => {
            super::assign(node, source, locals, |rhs, locals| {
                eval_expr(rhs, source, dirs, helpers, locals)
            });
        }
        "property_declaration" => bind_prop(node, source, dirs, helpers, locals),
        "function_declaration" => {
            let mut inner = super::swift_eval::parameter_bindings(node, source);
            if let Some(body) = node.child_by_field_name("body") {
                visit(body, display, source, dirs, helpers, &mut inner, findings);
            }
            return;
        }
        "call_expression" => {
            if let Some(callee) = node.named_child(0) {
                let callee_text = source.get(callee.byte_range()).unwrap_or("").trim();
                let member = callee_text.rsplit('.').next().unwrap_or("");
                let manager = callee.named_child(0).is_some_and(|recv| {
                    eval_expr(recv, source, dirs, helpers, locals) == PathKind::FileManager
                });
                if manager
                    && matches!(
                        member,
                        "contentsOfDirectory" | "subpathsOfDirectory" | "enumerator"
                    )
                {
                    if let Some(arg) = first_arg_value(node) {
                        let k = eval_expr(arg, source, dirs, helpers, locals);
                        if let Some(origin) = k.is_live() {
                            findings.push(finding(
                                display,
                                node.start_position().row + 1,
                                member,
                                origin,
                            ));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    let mut c = node.walk();
    for child in node.named_children(&mut c) {
        visit(child, display, source, dirs, helpers, locals, findings);
    }
}

fn bind_prop(
    node: Node<'_>,
    source: &str,
    dirs: &[&str],
    helpers: &HashMap<String, PathKind>,
    locals: &mut HashMap<String, PathKind>,
) {
    let mut c = node.walk();
    let kids: Vec<_> = node.named_children(&mut c).collect();
    let name = kids
        .iter()
        .find(|n| n.kind() == "pattern")
        .and_then(|p| source.get(p.byte_range()))
        .map(|s| s.trim().to_string());
    let init = kids.last().copied();
    if let (Some(name), Some(init)) = (name, init) {
        locals.insert(name, eval_expr(init, source, dirs, helpers, locals));
    }
}
