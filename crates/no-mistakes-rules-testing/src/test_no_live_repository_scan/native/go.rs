use super::go_eval::{check_scan_call, collect_imports, eval_expr};
use super::{unanalyzable, PathKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub(super) struct GoImports {
    pub(super) os: HashSet<String>,
    pub(super) filepath: HashSet<String>,
    pub(super) ioutil: HashSet<String>,
    pub(super) testing: HashSet<String>,
}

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
    let Some(tree) = parser.parse(source, None) else {
        return (
            Vec::new(),
            vec![unanalyzable(display, 1, "failed to parse Go file".into())],
        );
    };
    if tree.root_node().has_error() {
        return (
            Vec::new(),
            vec![unanalyzable(
                display,
                1,
                "incomplete or invalid Go syntax tree".into(),
            )],
        );
    }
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
        let Some(body) = child.child_by_field_name("body") else {
            continue;
        };
        let t_names = testing_t_set(child, source, &imp.testing);
        let mut locals = HashMap::new();
        visit_body(body, display, &ctx, &t_names, &mut locals, &mut findings);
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
    for child in root.named_children(&mut cursor) {
        if child.kind() != "function_declaration" {
            continue;
        }
        let (Some(name), Some(body)) = (
            child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range())),
            child.child_by_field_name("body"),
        ) else {
            continue;
        };
        let t_names = testing_t_set(child, source, &imp.testing);
        let mut locals = HashMap::new();
        let mut ret = None;
        let mut c = body.walk();
        let container = body
            .named_children(&mut c)
            .find(|n| n.kind() == "statement_list")
            .unwrap_or(body);
        let mut sc = container.walk();
        for stmt in container.named_children(&mut sc) {
            match stmt.kind() {
                "short_var_declaration" | "assignment_statement" => {
                    bind_assign(stmt, &ctx, &t_names, &mut locals);
                }
                "return_statement" => {
                    if let Some(expr) = stmt
                        .named_child(0)
                        .and_then(|e| e.named_child(0).or(Some(e)))
                    {
                        ret = Some(eval_expr(expr, &ctx, &t_names, &locals));
                    }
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

fn bind_assign(
    node: Node<'_>,
    ctx: &GoCtx<'_>,
    t_names: &HashSet<String>,
    locals: &mut HashMap<String, PathKind>,
) {
    if let (Some(l), Some(r)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
    ) {
        // Go evaluates all right-hand expressions before updating any target.
        let values: Vec<_> = r
            .named_children(&mut r.walk())
            .filter(|expr| !expr.is_extra())
            .map(|expr| eval_expr(expr, ctx, t_names, locals))
            .collect();
        let targets: Vec<_> = l
            .named_children(&mut l.walk())
            .filter(|expr| !expr.is_extra())
            .collect();
        let pair = targets.len() == 2
            && matches!(
                values.as_slice(),
                [PathKind::Root("os.Getwd", 0) | PathKind::OwnedTemp(0)]
            );
        let mut values = (targets.len() == values.len() || pair)
            .then_some(values)
            .into_iter()
            .flatten();
        for lhs in targets {
            let value = values.next().unwrap_or(PathKind::Unresolved);
            if lhs.kind() == "identifier" {
                locals.insert(ctx.source[lhs.byte_range()].to_owned(), value);
            }
        }
    }
}
