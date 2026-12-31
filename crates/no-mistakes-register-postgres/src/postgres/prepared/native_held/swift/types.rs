//! Swift type and constructor classification for held-client analysis.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::extract_expr;
use super::helpers::extract_lambda;
use super::{find_child, find_descendant, SwiftCtx};
use tree_sitter::Node;

pub(super) fn call_arg_nodes(call: Node<'_>) -> Vec<Node<'_>> {
    let Some(suffix) =
        find_child(call, "call_suffix").or_else(|| find_child(call, "constructor_suffix"))
    else {
        return Vec::new();
    };
    let Some(args) = find_child(suffix, "value_arguments") else {
        return Vec::new();
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .filter(|c| c.kind() == "value_argument")
        .filter_map(|arg| {
            let mut acur = arg.walk();
            arg.child_by_field_name("value")
                .or_else(|| arg.named_children(&mut acur).last())
        })
        .collect()
}

pub(super) fn lower_dynamic_nav(
    callee_node: Node<'_>,
    line: usize,
    closure: Option<Node<'_>>,
    ctx: &mut SwiftCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    if let Some(target) = callee_node
        .child_by_field_name("target")
        .or_else(|| callee_node.named_child(0))
    {
        extract_expr(target, None, None, ctx, out);
    }
    if ctx.has_driver_import() {
        let method = callee_node
            .child_by_field_name("suffix")
            .or_else(|| callee_node.named_child(1))
            .and_then(|s| find_descendant(s, "simple_identifier"))
            .map(|n| ctx.text(n));
        if let Some(m) = method.filter(|m| {
            matches!(
                *m,
                "withConnection" | "withTransaction" | "leaseConnection" | "requestConnection"
            )
        }) {
            out.push(StmtIr::Unanalyzable {
                line,
                callee: format!("<dynamic>.{m}"),
            });
        }
    }
    if let Some(lam) = closure {
        out.push(StmtIr::Block {
            body: extract_lambda(lam, ctx).1,
            runs_defers: true,
            propagates_return: false,
        });
    }
}

pub(super) fn classify_type(ty: &str, ctx: &SwiftCtx<'_>) -> BindingKind {
    let base = unwrap_optional(ty.trim());
    if base.is_empty() {
        return BindingKind::Unknown;
    }
    if is_pool_type(base, ctx) {
        return BindingKind::Pool;
    }
    if (base.starts_with('[') && base.ends_with(']'))
        || base.starts_with('(')
        || is_swift_stdlib_non_pool(base)
        || is_known_framework_non_pool(base, ctx)
    {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
}

pub(super) fn is_release_method(method: &str) -> bool {
    matches!(method, "close" | "release")
}

pub(super) fn is_pool_type(ty: &str, ctx: &SwiftCtx<'_>) -> bool {
    let base = unwrap_optional(ty.trim());
    base == "PostgresNIO.PostgresClient"
        || base == "PostgresNIO.EventLoopGroupConnectionPool"
        || base.starts_with("PostgresNIO.EventLoopGroupConnectionPool<")
        || (ctx.imports.contains("PostgresNIO")
            && (matches!(base, "PostgresClient" | "EventLoopGroupConnectionPool")
                || base.starts_with("EventLoopGroupConnectionPool<")))
}

pub(super) fn is_pool_ctor_callee(callee: &str, ctx: &SwiftCtx<'_>) -> bool {
    callee == "PostgresNIO.PostgresClient"
        || callee == "PostgresNIO.EventLoopGroupConnectionPool"
        || (ctx.imports.contains("PostgresNIO")
            && matches!(callee, "PostgresClient" | "EventLoopGroupConnectionPool"))
}

pub(super) fn extract_init_ctor_callee(mut cur: Node<'_>, src: &[u8]) -> Option<String> {
    while matches!(cur.kind(), "try_expression" | "await_expression") {
        let mut walk = cur.walk();
        cur = cur.named_children(&mut walk).last()?;
    }
    if cur.kind() != "call_expression" {
        return None;
    }
    let callee = cur.named_child(0)?;
    match callee.kind() {
        "simple_identifier" => callee.utf8_text(src).ok().map(ToOwned::to_owned),
        "navigation_expression" => nav_callee_text(callee, src),
        _ => None,
    }
}

fn nav_callee_text(callee: Node<'_>, src: &[u8]) -> Option<String> {
    let target = callee
        .child_by_field_name("target")
        .or_else(|| callee.named_child(0))?;
    let suffix = callee
        .child_by_field_name("suffix")
        .or_else(|| callee.named_child(1))?;
    let left = target.utf8_text(src).ok()?;
    let right = find_descendant(suffix, "simple_identifier").and_then(|n| n.utf8_text(src).ok())?;
    Some(format!("{left}.{right}"))
}

fn unwrap_optional(mut ty: &str) -> &str {
    loop {
        if let Some(inner) = ty.strip_suffix('?').or_else(|| ty.strip_suffix('!')) {
            ty = inner.trim();
        } else if let Some(inner) = ty
            .strip_prefix("Optional<")
            .and_then(|s| s.strip_suffix('>'))
        {
            ty = inner.trim();
        } else {
            return ty;
        }
    }
}

fn is_swift_stdlib_non_pool(ty: &str) -> bool {
    let head = ty.split('<').next().unwrap_or(ty).trim();
    matches!(
        head,
        "String"
            | "Substring"
            | "Int"
            | "Int8"
            | "Int16"
            | "Int32"
            | "Int64"
            | "UInt"
            | "UInt8"
            | "UInt16"
            | "UInt32"
            | "UInt64"
            | "Bool"
            | "Double"
            | "Float"
            | "Character"
            | "Void"
            | "Never"
            | "Array"
            | "Dictionary"
            | "Set"
    )
}

fn is_known_framework_non_pool(ty: &str, ctx: &SwiftCtx<'_>) -> bool {
    if ty == "PostgresNIO.PostgresConnection"
        || (ty == "PostgresConnection" && ctx.imports.contains("PostgresNIO"))
    {
        return true;
    }
    let (module, short) = match ty.split_once('.') {
        Some((m, s)) => (Some(m), s),
        None => (None, ty),
    };
    let matches_mod = |expected: &str| {
        module == Some(expected) || (module.is_none() && ctx.imports.contains(expected))
    };
    match short {
        "Data" | "Date" | "URL" | "UUID" | "NSLock" | "NSRecursiveLock" | "URLSession"
        | "FileManager" => matches_mod("Foundation"),
        "DispatchSemaphore" | "DispatchQueue" => {
            matches_mod("Dispatch") || matches_mod("Foundation")
        }
        _ => false,
    }
}
