use super::csharp_eval::{eval_expr, first_arg};
use super::csharp_locals::{bind_locals, has_system_io_using, is_dir_info_expr, is_dir_info_type};
use super::{finding, unanalyzable, PathKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub(super) struct CsharpLocals {
    pub(super) paths: HashMap<String, PathKind>,
    pub(super) dir_infos: HashSet<String>,
}

pub(super) fn scan(
    display: &str,
    source: &str,
    dirs: &[&str],
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (
            Vec::new(),
            vec![unanalyzable(display, 1, "failed to parse C# file".into())],
        );
    };
    if tree.root_node().has_error() {
        return (
            Vec::new(),
            vec![unanalyzable(
                display,
                1,
                "incomplete or invalid C# syntax tree".into(),
            )],
        );
    }
    let has_io = has_system_io_using(tree.root_node(), source);
    let helpers = collect_helpers(tree.root_node(), source, dirs, has_io);
    let ctx = CsharpCtx {
        source,
        dirs,
        has_io,
        helpers: &helpers,
    };
    let mut findings = Vec::new();
    let mut locals = CsharpLocals::default();
    visit(tree.root_node(), display, &ctx, &mut locals, &mut findings);
    (findings, Vec::new())
}

pub(super) struct CsharpCtx<'a> {
    pub(super) source: &'a str,
    pub(super) dirs: &'a [&'a str],
    pub(super) has_io: bool,
    pub(super) helpers: &'a HashMap<String, PathKind>,
}

fn collect_helpers(
    root: Node<'_>,
    source: &str,
    dirs: &[&str],
    has_io: bool,
) -> HashMap<String, PathKind> {
    let mut map = HashMap::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "method_declaration" {
            let name = node
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
                .unwrap_or("");
            if let Some(body) = node.child_by_field_name("body") {
                let (mut locals, mut ret, mut c) = (CsharpLocals::default(), None, body.walk());
                let ctx = CsharpCtx {
                    source,
                    dirs,
                    has_io,
                    helpers: &map,
                };
                for stmt in body.named_children(&mut c) {
                    if stmt.kind() == "local_declaration_statement" {
                        bind_locals(stmt, &ctx, &mut locals);
                    } else if stmt.kind() == "return_statement" {
                        ret = stmt
                            .named_child(0)
                            .map(|e| eval_expr(e, &ctx, &locals.paths));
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
    ctx: &CsharpCtx<'_>,
    locals: &mut CsharpLocals,
    findings: &mut Vec<RuleFinding>,
) {
    match node.kind() {
        "assignment_expression" => {
            super::assign(node, ctx.source, &mut locals.paths, |rhs, paths| {
                eval_expr(rhs, ctx, paths)
            });
        }
        "local_declaration_statement" => bind_locals(node, ctx, locals),
        "method_declaration" => {
            if let Some(body) = node.child_by_field_name("body") {
                visit(body, display, ctx, &mut CsharpLocals::default(), findings);
            }
            return;
        }
        "invocation_expression" => check_invocation(node, display, ctx, locals, findings),
        _ => {}
    }
    let mut c = node.walk();
    for child in node.named_children(&mut c) {
        visit(child, display, ctx, locals, findings);
    }
}

fn check_invocation(
    node: Node<'_>,
    display: &str,
    ctx: &CsharpCtx<'_>,
    locals: &CsharpLocals,
    findings: &mut Vec<RuleFinding>,
) {
    let Some(func) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_access_expression")
    else {
        return;
    };
    let recv = func.child_by_field_name("expression");
    let recv_text = recv
        .and_then(|r| ctx.source.get(r.byte_range()))
        .unwrap_or("")
        .trim();
    let recv_clean = recv_text.trim_start_matches("global::");
    let member = func
        .child_by_field_name("name")
        .and_then(|n| ctx.source.get(n.byte_range()))
        .unwrap_or("")
        .trim();
    if !matches!(
        member,
        "GetFiles"
            | "GetDirectories"
            | "GetFileSystemEntries"
            | "EnumerateFiles"
            | "EnumerateDirectories"
            | "EnumerateFileSystemEntries"
    ) {
        return;
    }
    let target = if recv_clean == "System.IO.Directory" || (ctx.has_io && recv_clean == "Directory")
    {
        first_arg(node).map(|arg| ("Directory", eval_expr(arg, ctx, &locals.paths)))
    } else if let Some(r) = recv.filter(|r| r.kind() == "object_creation_expression") {
        let ty = r
            .child_by_field_name("type")
            .and_then(|t| ctx.source.get(t.byte_range()))
            .unwrap_or("");
        is_dir_info_type(ty, ctx.has_io)
            .then(|| first_arg(r).map(|arg| ("DirectoryInfo", eval_expr(arg, ctx, &locals.paths))))
            .flatten()
    } else if recv.is_some_and(|r| r.kind() == "identifier") && locals.dir_infos.contains(recv_text)
    {
        let kind = locals
            .paths
            .get(recv_text)
            .copied()
            .unwrap_or(PathKind::Unresolved);
        Some(("DirectoryInfo", kind))
    } else {
        recv.filter(|r| is_dir_info_expr(*r, ctx, locals))
            .map(|r| ("DirectoryInfo", eval_expr(r, ctx, &locals.paths)))
    };
    if let Some((prefix, kind)) = target {
        if let Some(origin) = kind.is_live() {
            findings.push(finding(
                display,
                node.start_position().row + 1,
                &format!("{prefix}.{member}"),
                origin,
            ));
        }
    }
}
