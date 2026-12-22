use super::super::scope::{self, Handle};
use super::{format, Part, Source, Text};
use std::collections::BTreeMap;
use syn::{BinOp, Expr, ExprLit, Lit};

pub(crate) fn expression(scopes: &[BTreeMap<String, Handle>], expr: &Expr) -> Text {
    let expr = peel(expr);
    if let Some(key) = environment_key(expr) {
        return Text {
            parts: vec![Part::Hole(Source::Environment { key })],
        };
    }
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => Text::literal(&literal.value()),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            let mut text = expression(scopes, &binary.left);
            text.append(expression(scopes, &binary.right));
            text
        }
        Expr::Macro(invocation) if format::is_format(&invocation.mac) => {
            format::compose(scopes, invocation)
        }
        Expr::Match(matched) => match_literals(matched),
        Expr::Path(path) => path
            .path
            .get_ident()
            .map(|ident| named(scopes, &ident.to_string()))
            .unwrap_or_else(Text::unknown),
        _ => Text::unknown(),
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
    Text {
        parts: vec![Part::Hole(Source::Unknown)],
    }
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
pub(crate) fn composition(scopes: &[BTreeMap<String, Handle>], expr: &Expr) -> Option<Text> {
    let expr = peel(expr);
    if environment_key(expr).is_some() {
        return Some(expression(scopes, expr));
    }
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(_), ..
        })
        | Expr::Match(_)
        | Expr::Macro(_) => Some(expression(scopes, expr)),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            Some(expression(scopes, expr))
        }
        Expr::Path(path) => path.path.get_ident().and_then(|ident| {
            match scope::lookup(scopes, &ident.to_string()) {
                Some(Handle::Text(_)) => Some(expression(scopes, expr)),
                _ => None,
            }
        }),
        _ => None,
    }
}

pub(crate) fn named(scopes: &[BTreeMap<String, Handle>], name: &str) -> Text {
    match scope::lookup(scopes, name) {
        Some(Handle::Text(text)) => text,
        Some(Handle::Input {
            index, name, ty, ..
        }) => Text {
            parts: vec![Part::Hole(Source::Parameter {
                index,
                name,
                bounded: ty.bounded(),
            })],
        },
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
                "unwrap" | "expect" | "as_str" | "to_owned" | "to_string" | "clone"
            ) && call.args.is_empty() =>
        {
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
