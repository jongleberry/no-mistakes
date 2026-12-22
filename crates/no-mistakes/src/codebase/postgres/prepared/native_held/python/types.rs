//! Python type-annotation and constructor classification for held-client analysis.
use super::super::model::BindingKind;
use super::nested::{is_builtin_non_pool_type, is_stdlib_non_pool_module};
use super::PyCtx;
use ruff_python_ast::{Expr, Operator};

pub(super) fn classify_annotation(expr: &Expr, ctx: &PyCtx) -> BindingKind {
    classify_inner(expr, ctx, true)
}

fn classify_inner(expr: &Expr, ctx: &PyCtx, allow_string: bool) -> BindingKind {
    match expr {
        Expr::StringLiteral(s) if allow_string => {
            let text = s.value.to_str();
            ruff_python_parser::parse_expression(text)
                .map(|parsed| classify_inner(parsed.expr(), ctx, false))
                .unwrap_or(BindingKind::Unknown)
        }
        Expr::NoneLiteral(_) => BindingKind::NonPool,
        Expr::Name(n) => classify_name(n.id.as_str(), ctx),
        Expr::Attribute(_) => classify_attr(expr, ctx),
        Expr::BinOp(b) if b.op == Operator::BitOr => combine_union([
            classify_inner(&b.left, ctx, allow_string),
            classify_inner(&b.right, ctx, allow_string),
        ]),
        Expr::Subscript(s) => classify_subscript(s, ctx, allow_string),
        _ => BindingKind::Unknown,
    }
}

fn classify_name(name: &str, ctx: &PyCtx) -> BindingKind {
    if ctx.pool_ctors.contains(name) {
        return BindingKind::Pool;
    }
    if is_builtin_non_pool_type(name) {
        return BindingKind::NonPool;
    }
    if ctx
        .imported_syms
        .get(name)
        .is_some_and(|(module, _, level)| *level == 0 && is_stdlib_non_pool_module(module))
    {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
}

fn classify_attr(expr: &Expr, ctx: &PyCtx) -> BindingKind {
    let Some(parts) = attr_segments(expr) else {
        return BindingKind::Unknown;
    };
    if is_pool_attr_path(&parts, ctx) {
        return BindingKind::Pool;
    }
    let root = parts[0];
    if ctx.pool_mods.contains(root)
        || ctx
            .modules
            .get(root)
            .is_some_and(|m| is_stdlib_non_pool_module(m))
    {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
}

fn is_pool_attr_path(parts: &[&str], ctx: &PyCtx) -> bool {
    match parts {
        [m, "ConnectionPool" | "AsyncConnectionPool"] => {
            ctx.modules.get(*m).is_some_and(|f| f == "psycopg_pool")
        }
        [m, "Pool"] => ctx
            .modules
            .get(*m)
            .is_some_and(|f| matches!(f.as_str(), "asyncpg" | "asyncpg.pool")),
        [m, "pool", "Pool"] => {
            ctx.modules.get(*m).is_some_and(|f| f == "asyncpg")
                || (*m == "asyncpg" && ctx.modules.contains_key("asyncpg.pool"))
        }
        _ => false,
    }
}

fn classify_subscript(
    s: &ruff_python_ast::ExprSubscript,
    ctx: &PyCtx,
    allow_string: bool,
) -> BindingKind {
    if classify_inner(&s.value, ctx, allow_string) == BindingKind::Pool {
        return BindingKind::Pool;
    }
    let Some(outer) = subscript_outer_name(&s.value) else {
        return BindingKind::Unknown;
    };
    match outer {
        "Optional" | "ClassVar" | "Final" => classify_inner(&s.slice, ctx, allow_string),
        "Union" => match &*s.slice {
            Expr::Tuple(t) => {
                combine_union(t.elts.iter().map(|e| classify_inner(e, ctx, allow_string)))
            }
            other => classify_inner(other, ctx, allow_string),
        },
        "Annotated" => match &*s.slice {
            Expr::Tuple(t) => t.elts.first().map_or(BindingKind::Unknown, |e| {
                classify_inner(e, ctx, allow_string)
            }),
            other => classify_inner(other, ctx, allow_string),
        },
        "list" | "dict" | "set" | "frozenset" | "tuple" | "List" | "Dict" | "Set" | "FrozenSet"
        | "Tuple" | "Sequence" | "Mapping" | "MutableMapping" | "Iterable" => BindingKind::NonPool,
        _ => BindingKind::Unknown,
    }
}

fn subscript_outer_name(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Name(n) => Some(n.id.as_str()),
        Expr::Attribute(a) => match &*a.value {
            Expr::Name(m) if matches!(m.id.as_str(), "typing" | "collections") => {
                Some(a.attr.as_str())
            }
            _ => None,
        },
        _ => None,
    }
}

fn combine_union(iter: impl IntoIterator<Item = BindingKind>) -> BindingKind {
    let mut saw_any = false;
    let mut all_non_pool = true;
    for kind in iter {
        saw_any = true;
        if kind == BindingKind::Pool {
            return BindingKind::Pool;
        }
        if kind != BindingKind::NonPool {
            all_non_pool = false;
        }
    }
    if saw_any && all_non_pool {
        BindingKind::NonPool
    } else {
        BindingKind::Unknown
    }
}

fn attr_segments(mut expr: &Expr) -> Option<Vec<&str>> {
    let mut rev = Vec::new();
    while let Expr::Attribute(a) = expr {
        rev.push(a.attr.as_str());
        expr = &a.value;
    }
    let Expr::Name(n) = expr else {
        return None;
    };
    rev.push(n.id.as_str());
    rev.reverse();
    Some(rev)
}
