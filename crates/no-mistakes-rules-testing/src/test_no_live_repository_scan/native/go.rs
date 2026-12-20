use super::go_assign::bind_assign;
use super::go_eval::{check_scan_call, collect_imports, eval_expr, GoImports};
use super::{unanalyzable, PathKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser};

pub(super) struct GoCtx<'a> {
    pub(super) source: &'a str,
    pub(super) dirs: &'a [&'a str],
    pub(super) imp: &'a GoImports,
    pub(super) helpers: &'a HashMap<String, PathKind>,
}

pub(super) fn scan(
    display: &str,
    source: &str,
    dirs: &[&str],
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .expect("compatible Go grammar");
    let tree = match parser.parse(source, None) {
        Some(t) if !t.root_node().has_error() => t,
        Some(_) => {
            return (
                Vec::new(),
                vec![unanalyzable(
                    display,
                    1,
                    "incomplete or invalid Go syntax tree".into(),
                )],
            );
        }
        None => {
            return (
                Vec::new(),
                vec![unanalyzable(display, 1, "failed to parse Go file".into())],
            );
        }
    };
    let imp = collect_imports(tree.root_node(), source);
    let helpers = collect_helper_returns(tree.root_node(), source, &imp, dirs);
    let ctx = GoCtx {
        source,
        dirs,
        imp: &imp,
        helpers: &helpers,
    };
    let mut findings = Vec::new();
    let mut cursor = tree.root_node().walk();
    for child in tree
        .root_node()
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "function_declaration")
    {
        let name = child
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            .unwrap_or("");
        let is_test =
            name.starts_with("Test") || name.starts_with("Benchmark") || name.starts_with("Fuzz");
        if let Some(body) = is_test.then(|| child.child_by_field_name("body")).flatten() {
            let t_names = testing_t_set(child, source, &imp.testing);
            visit_body(
                body,
                display,
                &ctx,
                &t_names,
                &mut HashMap::new(),
                &mut findings,
            );
        }
    }
    (findings, Vec::new())
}

fn testing_t_set(node: Node<'_>, source: &str, testing: &HashSet<String>) -> HashSet<String> {
    crate::test_no_duplicate_bodies::native::go::testing_t_param(node, source, testing)
        .into_iter()
        .collect()
}

fn collect_helper_returns(
    root: Node<'_>,
    source: &str,
    imp: &GoImports,
    dirs: &[&str],
) -> HashMap<String, PathKind> {
    let empty = HashMap::new();
    let ctx = GoCtx {
        source,
        dirs,
        imp,
        helpers: &empty,
    };
    let mut map = HashMap::new();
    let mut cursor = root.walk();
    for child in root
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "function_declaration")
    {
        let Some(name) = child
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
        else {
            continue;
        };
        let Some(body) = child.child_by_field_name("body") else {
            continue;
        };
        let (t_names, mut locals, mut ret) = (
            testing_t_set(child, source, &imp.testing),
            HashMap::new(),
            None,
        );
        let container = body
            .named_children(&mut body.walk())
            .find(|n| n.kind() == "statement_list")
            .unwrap_or(body);
        for stmt in container.named_children(&mut container.walk()) {
            match stmt.kind() {
                "short_var_declaration" | "assignment_statement" => {
                    bind_assign(stmt, &ctx, &t_names, &mut locals);
                }
                "return_statement" => {
                    ret = stmt
                        .named_child(0)
                        .and_then(|e| e.named_child(0).or(Some(e)))
                        .map(|expr| eval_expr(expr, &ctx, &t_names, &locals));
                }
                _ => {}
            }
        }
        if let Some(r) = ret {
            map.insert(name.to_string(), r);
        }
    }
    map
}

fn visit_body(
    node: Node<'_>,
    display: &str,
    ctx: &GoCtx<'_>,
    t_names: &HashSet<String>,
    locals: &mut HashMap<String, PathKind>,
    findings: &mut Vec<RuleFinding>,
) {
    match node.kind() {
        "short_var_declaration" | "assignment_statement" => bind_assign(node, ctx, t_names, locals),
        "call_expression" => check_scan_call(node, display, ctx, t_names, locals, findings),
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        visit_body(child, display, ctx, t_names, locals, findings);
    }
}
