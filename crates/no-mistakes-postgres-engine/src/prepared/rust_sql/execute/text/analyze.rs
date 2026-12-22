use super::super::scope::{self, Handle};
use super::{format, Part, Source, Text};
use std::collections::BTreeMap;
use syn::{BinOp, Expr, ExprLit, Lit};

pub(crate) fn expression(
    scopes: &[BTreeMap<String, Handle>],
    expr: &Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Text {
    if let Some(inner) = assert_sql_safe(expr, bindings, locals) {
        return expression(scopes, inner, bindings, locals);
    }
    let expr = peel(expr);
    if let Some(inner) = assert_sql_safe(expr, bindings, locals) {
        return expression(scopes, inner, bindings, locals);
    }
    if let Some(key) = environment_key(expr) {
        return Text::from_parts(vec![Part::Hole(Source::Environment { key })]);
    }
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => Text::literal(&literal.value()),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            let mut text = expression(scopes, &binary.left, bindings, locals);
            text.append(expression(scopes, &binary.right, bindings, locals));
            text
        }
        Expr::Macro(invocation) if format::is_format(&invocation.mac) => {
            format::compose(scopes, invocation, bindings, locals)
        }
        Expr::Match(matched) => match_literals(matched),
        Expr::If(if_expr) => {
            let mut out = block_tail(&if_expr.then_branch)
                .map(|tail| expression(scopes, tail, bindings, locals))
                .unwrap_or_else(Text::unknown);
            let other = match &if_expr.else_branch {
                Some((_, else_expr)) => match else_expr.as_ref() {
                    Expr::Block(block) => block_tail(&block.block)
                        .map(|tail| expression(scopes, tail, bindings, locals))
                        .unwrap_or_else(Text::unknown),
                    expr => expression(scopes, expr, bindings, locals),
                },
                None => Text::unknown(),
            };
            out.union(&other);
            out
        }
        Expr::Path(path) => path
            .path
            .get_ident()
            .map(|ident| named(scopes, &ident.to_string()))
            .unwrap_or_else(Text::unknown),
        _ => Text::unknown(),
    }
}

/// An if/else block composes only when it is a single tail expression; any
/// statement series is opaque.
fn block_tail(block: &syn::Block) -> Option<&Expr> {
    if block.stmts.len() != 1 {
        return None;
    }
    match block.stmts.last()? {
        syn::Stmt::Expr(expr, None) => Some(expr),
        _ => None,
    }
}

/// A match whose non-diverging arms all produce string literals is bounded:
/// one literal inline when every arm agrees, otherwise a single opaque hole.
/// Any other arm body makes the whole value opaque.
fn match_literals(matched: &syn::ExprMatch) -> Text {
    let mut values = Vec::new();
    for arm in &matched.arms {
        if diverges(&arm.body) {
            continue;
        }
        match peel(&arm.body) {
            Expr::Lit(ExprLit {
                lit: Lit::Str(literal),
                ..
            }) => values.push(literal.value()),
            _ => return Text::unknown(),
        }
    }
    if values.is_empty() {
        return Text::unknown();
    }
    if values.iter().all(|value| value == &values[0]) {
        return Text::literal(&values[0]);
    }
    Text::from_parts(vec![Part::Hole(Source::Unknown)])
}

fn diverges(expr: &Expr) -> bool {
    match peel(expr) {
        Expr::Macro(invocation) => invocation.mac.path.segments.last().is_some_and(|segment| {
            matches!(
                segment.ident.to_string().as_str(),
                "panic" | "unreachable" | "todo" | "unimplemented"
            )
        }),
        Expr::Return(_) | Expr::Break(_) | Expr::Continue(_) => true,
        _ => false,
    }
}

/// Analyze syntax that is visibly textual. Opaque values stay ordinary values,
/// so opaque SQL cannot acquire unsafe identifier provenance by accident.
pub(crate) fn composition(
    scopes: &[BTreeMap<String, Handle>],
    expr: &Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Option<Text> {
    let expr = peel(expr);
    if environment_key(expr).is_some() {
        return Some(expression(scopes, expr, bindings, locals));
    }
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(_), ..
        })
        | Expr::Match(_)
        | Expr::If(_)
        | Expr::Macro(_) => Some(expression(scopes, expr, bindings, locals)),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            Some(expression(scopes, expr, bindings, locals))
        }
        Expr::Path(path) => path.path.get_ident().and_then(|ident| {
            match scope::lookup(scopes, &ident.to_string()) {
                Some(Handle::Text { .. }) => Some(expression(scopes, expr, bindings, locals)),
                _ => None,
            }
        }),
        Expr::Call(_) if assert_sql_safe(expr, bindings, locals).is_some() => {
            Some(expression(scopes, expr, bindings, locals))
        }
        _ => None,
    }
}

/// SQLx 0.9 wraps non-'static SQL strings in `AssertSqlSafe(..)`; the wrapper
/// is transparent for analysis, so the inner expression composes the text.
/// Only the real `sqlx::AssertSqlSafe` unwraps, resolved through imports.
fn assert_sql_safe<'a>(
    expr: &'a Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Option<&'a Expr> {
    let Expr::Call(call) = expr else { return None };
    if call.args.len() != 1 {
        return None;
    }
    let path = super::super::super::callee::path(&call.func)?;
    let resolved = crate::prepared::rust_sql::resolve(bindings, locals, path, false)?;
    if resolved != "AssertSqlSafe" {
        return None;
    }
    call.args.first()
}

pub(crate) fn named(scopes: &[BTreeMap<String, Handle>], name: &str) -> Text {
    match scope::lookup(scopes, name) {
        Some(Handle::Text { text, .. }) => text,
        Some(Handle::Input {
            index, name, ty, ..
        }) => Text::from_parts(vec![Part::Hole(Source::Parameter {
            index,
            name,
            bounded: ty.bounded(),
        })]),
        _ => Text::unknown(),
    }
}

fn peel(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => peel(&inner.expr),
        Expr::Reference(inner) => peel(&inner.expr),
        Expr::Try(inner) => peel(&inner.expr),
        Expr::MethodCall(call)
            if matches!(
                call.method.to_string().as_str(),
                "unwrap" | "as_str" | "to_owned" | "to_string" | "clone"
            ) && call.args.is_empty() =>
        {
            peel(&call.receiver)
        }
        // `expect` always carries its message; the value is still the receiver's.
        Expr::MethodCall(call) if call.method == "expect" && call.args.len() == 1 => {
            peel(&call.receiver)
        }
        _ => expr,
    }
}

fn environment_key(expr: &Expr) -> Option<Option<String>> {
    let Expr::Call(call) = expr else { return None };
    let path = super::super::super::callee::path(&call.func)?;
    let names: Vec<_> = path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    let env = matches!(names.as_slice(), [std, env, var] if std == "std" && env == "env" && var == "var")
        || matches!(names.as_slice(), [env, var] if env == "env" && var == "var");
    if !env {
        return None;
    }
    let key = call.args.first().and_then(|arg| match peel(arg) {
        Expr::Lit(ExprLit {
            lit: Lit::Str(key), ..
        }) => Some(key.value()),
        _ => None,
    });
    Some(key)
}
