use super::super::scope::{self, Handle};
use super::{format, literals, Part, Source, Text};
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
        // An empty string constructor starts empty text, so SQL built up with
        // `push_str` or `+=` composes instead of vanishing.
        Expr::Call(call) if string_empty_constructor(&call.func) => Text::default(),
        Expr::Macro(invocation) if format::is_format(&invocation.mac) => {
            format::compose(scopes, invocation, bindings, locals)
        }
        Expr::Match(matched) => literals::match_literals(scopes, matched, bindings, locals),
        Expr::If(if_expr) => {
            let mut then_scopes = scopes.to_vec();
            for pattern in scope::let_patterns(&if_expr.cond) {
                then_scopes = scope::with_pattern(&then_scopes, pattern);
            }
            let then = &then_scopes[..];
            let mut out = literals::block_tail(&if_expr.then_branch)
                .map(|tail| expression(then, tail, bindings, locals))
                .unwrap_or_else(Text::unknown);
            let other = match &if_expr.else_branch {
                Some((_, else_expr)) => match else_expr.as_ref() {
                    Expr::Block(block) => literals::block_tail(&block.block)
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

/// Analyze syntax that is visibly textual. Opaque values stay ordinary values,
/// so opaque SQL cannot acquire unsafe identifier provenance by accident. A
/// copy of a parameter or of tracked text keeps the copied binding's identity;
/// anything composite carries no identity of its own here, so the caller
/// assigns the expression's.
pub(crate) fn composition(
    scopes: &[BTreeMap<String, Handle>],
    expr: &Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Option<(Option<u32>, Text)> {
    let expr = peel(expr);
    if environment_key(expr).is_some() {
        return Some((None, expression(scopes, expr, bindings, locals)));
    }
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(_), ..
        })
        | Expr::Match(_)
        | Expr::If(_)
        | Expr::Macro(_) => Some((None, expression(scopes, expr, bindings, locals))),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            Some((None, expression(scopes, expr, bindings, locals)))
        }
        Expr::Path(path) => path.path.get_ident().and_then(|ident| {
            let handle = scope::lookup(scopes, &ident.to_string())?;
            super::handle_text(&handle)
        }),
        Expr::Call(call)
            if assert_sql_safe(expr, bindings, locals).is_some()
                || string_empty_constructor(&call.func) =>
        {
            Some((None, expression(scopes, expr, bindings, locals)))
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
        Some(handle) => super::handle_text(&handle)
            .map(|(_, text)| text)
            .unwrap_or_else(Text::unknown),
        None => Text::unknown(),
    }
}

pub(super) fn peel(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => peel(&inner.expr),
        Expr::Reference(inner) => peel(&inner.expr),
        Expr::Try(inner) => peel(&inner.expr),
        Expr::MethodCall(call)
            if matches!(
                call.method.to_string().as_str(),
                "unwrap" | "as_str" | "to_owned" | "to_string" | "clone" | "leak"
            ) && call.args.is_empty() =>
        {
            peel(&call.receiver)
        }
        // `expect` always carries its message; the value is still the receiver's.
        Expr::MethodCall(call) if call.method == "expect" && call.args.len() == 1 => {
            peel(&call.receiver)
        }
        // `String::from(x)` is a copy of `x`.
        Expr::Call(call) if call.args.len() == 1 && string_from(&call.func) => {
            peel(call.args.first().expect("one argument"))
        }
        _ => expr,
    }
}

// `String::new()`, `String::with_capacity(n)` and `String::default()` all
// produce an empty string; the argument count does not matter for emptiness.
fn string_empty_constructor(func: &Expr) -> bool {
    let Expr::Path(path) = func else { return false };
    let segments: Vec<_> = path
        .path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    matches!(segments.as_slice(), [.., string, constructor] if string == "String" && matches!(constructor.as_str(), "new" | "with_capacity" | "default"))
}

fn string_from(func: &Expr) -> bool {
    let Expr::Path(path) = func else { return false };
    let segments: Vec<_> = path
        .path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    matches!(segments.as_slice(), [.., string, from] if string == "String" && from == "from")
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
