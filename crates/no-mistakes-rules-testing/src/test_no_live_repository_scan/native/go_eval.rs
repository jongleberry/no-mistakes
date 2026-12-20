use super::go::GoCtx;
use super::{classify_literal, extend, finding, PathKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

#[derive(Default)]
pub(super) struct GoImports {
    pub(super) os: HashSet<String>,
    pub(super) filepath: HashSet<String>,
    pub(super) ioutil: HashSet<String>,
    pub(super) testing: HashSet<String>,
}

pub(super) fn collect_imports(root: Node<'_>, source: &str) -> GoImports {
    let mut imp = GoImports::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_spec" {
            let path = node
                .child_by_field_name("path")
                .and_then(|p| source.get(p.byte_range()))
                .map(|s| s.trim_matches(['"', '`']))
                .unwrap_or("");
            let alias = node
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
                .unwrap_or("");
            if alias != "_" {
                let target = match path {
                    "os" => Some((&mut imp.os, "os")),
                    "path/filepath" => Some((&mut imp.filepath, "filepath")),
                    "io/ioutil" => Some((&mut imp.ioutil, "ioutil")),
                    "testing" => Some((&mut imp.testing, "testing")),
                    _ => None,
                };
                if let Some((set, default)) = target {
                    set.insert(if alias.is_empty() { default } else { alias }.into());
                }
            }
        }
        let mut c = node.walk();
        stack.extend(node.named_children(&mut c));
    }
    imp
}

pub(super) fn check_scan_call(
    node: Node<'_>,
    display: &str,
    ctx: &GoCtx<'_>,
    t_names: &HashSet<String>,
    locals: &HashMap<String, PathKind>,
    findings: &mut Vec<RuleFinding>,
) {
    let Some(func) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "selector_expression")
    else {
        return;
    };
    let pkg = func
        .child_by_field_name("operand")
        .and_then(|n| ctx.source.get(n.byte_range()))
        .unwrap_or("");
    let field = func
        .child_by_field_name("field")
        .and_then(|n| ctx.source.get(n.byte_range()))
        .unwrap_or("");
    let is_scan = (ctx.imp.os.contains(pkg) && field == "ReadDir")
        || (ctx.imp.filepath.contains(pkg) && matches!(field, "Walk" | "WalkDir" | "Glob"))
        || (ctx.imp.ioutil.contains(pkg) && field == "ReadDir");
    if is_scan {
        if let Some(arg) = node
            .child_by_field_name("arguments")
            .and_then(|a| a.named_child(0))
        {
            if let Some(origin) = eval_expr(arg, ctx, t_names, locals).is_live() {
                findings.push(finding(
                    display,
                    node.start_position().row + 1,
                    &format!("{pkg}.{field}"),
                    origin,
                ));
            }
        }
    }
}

pub(super) fn eval_expr(
    expr: Node<'_>,
    ctx: &GoCtx<'_>,
    t_names: &HashSet<String>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    match expr.kind() {
        "interpreted_string_literal" | "raw_string_literal" => classify_literal(
            ctx.source
                .get(expr.byte_range())
                .unwrap_or("")
                .trim_matches(['"', '`']),
            ctx.dirs,
        ),
        "identifier" => ctx
            .source
            .get(expr.byte_range())
            .and_then(|n| locals.get(n).copied())
            .unwrap_or(PathKind::Unresolved),
        "call_expression" => eval_call(expr, ctx, t_names, locals),
        _ => PathKind::Unresolved,
    }
}

fn eval_call(
    expr: Node<'_>,
    ctx: &GoCtx<'_>,
    t_names: &HashSet<String>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let Some(func) = expr.child_by_field_name("function") else {
        return PathKind::Unresolved;
    };
    if func.kind() == "identifier" {
        return ctx
            .source
            .get(func.byte_range())
            .and_then(|n| ctx.helpers.get(n).copied())
            .unwrap_or(PathKind::Unresolved);
    }
    if func.kind() != "selector_expression" {
        return PathKind::Unresolved;
    }
    let pkg = func
        .child_by_field_name("operand")
        .and_then(|n| ctx.source.get(n.byte_range()))
        .unwrap_or("");
    let field = func
        .child_by_field_name("field")
        .and_then(|n| ctx.source.get(n.byte_range()))
        .unwrap_or("");
    if (t_names.contains(pkg) && field == "TempDir")
        || (ctx.imp.os.contains(pkg) && field == "MkdirTemp")
        || (ctx.imp.ioutil.contains(pkg) && field == "TempDir")
    {
        return PathKind::OwnedTemp(0);
    }
    if ctx.imp.os.contains(pkg) && field == "Getwd" {
        return PathKind::Root("os.Getwd", 0);
    }
    if ctx.imp.os.contains(pkg) && field == "TempDir" {
        return PathKind::Root("os.TempDir", 0);
    }
    if !(ctx.imp.filepath.contains(pkg) && field == "Join") {
        return PathKind::Unresolved;
    }
    let Some(args) = expr.child_by_field_name("arguments") else {
        return PathKind::Unresolved;
    };
    let mut c = args.walk();
    let items: Vec<_> = args.named_children(&mut c).collect();
    let Some(first) = items.first() else {
        return PathKind::Unresolved;
    };
    let mut cur = eval_expr(*first, ctx, t_names, locals);
    for part in &items[1..] {
        if matches!(
            part.kind(),
            "interpreted_string_literal" | "raw_string_literal"
        ) {
            cur = extend(
                cur,
                ctx.source
                    .get(part.byte_range())
                    .unwrap_or("")
                    .trim_matches(['"', '`']),
                ctx.dirs,
            );
        } else {
            return PathKind::Unresolved;
        }
    }
    cur
}
