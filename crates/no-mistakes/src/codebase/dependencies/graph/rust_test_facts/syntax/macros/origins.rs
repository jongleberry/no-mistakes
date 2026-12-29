//! Calls whose grammar is known only after checking the compiling target.
use super::super::Parsed;
use syn::{parse::Parser, punctuated::Punctuated, visit, Expr, Token};

pub(in super::super::super) const ASSERTIONS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
];
pub(in super::super::super) const ERRORS: &[&str] = &["bail", "ensure", "anyhow"];

#[derive(Default)]
pub(in super::super::super) struct Origins {
    pub(in super::super::super) block_item: bool,
    pub(in super::super::super) assertions: Option<usize>,
    pub(in super::super::super) errors: Option<usize>,
    pub(in super::super::super) imports: Vec<String>,
    pub(in super::super::super) bare: Vec<String>,
}

pub(super) fn error_call(visitor: &mut Parsed, invocation: &syn::Macro) -> bool {
    let path = &invocation.path;
    let Some(last) = path.segments.last() else {
        return false;
    };
    let name = &last.ident;
    let bare = path.get_ident().is_some();
    if visitor.glob != super::super::imports::Glob::None
        || !ERRORS.iter().any(|&known| *name == known)
        || (bare && !visitor.scope.is_empty())
        || (!bare && (path.segments.len() != 2 || path.segments[0].ident != "anyhow"))
    {
        return false;
    }
    let Ok(args) =
        Punctuated::<Expr, Token![,]>::parse_terminated.parse2(invocation.tokens.clone())
    else {
        return false;
    };
    let skip = usize::from(*name == "ensure");
    // Single-condition ensure! can format the operands of a comparison.
    if args.len() <= skip || !args.iter().all(ordinary) {
        return false;
    }
    visitor
        .origins
        .errors
        .get_or_insert(name.span().start().line);
    if bare {
        visitor.origins.bare.push(name.to_string());
    }
    // Retain possible expansion inputs even if a later binding defeats proof.
    visitor.unexpanded.macro_call(invocation, visitor.spot());
    visitor
        .formatting
        .message(name.span().start().line, args.iter().skip(skip));
    for expr in &args {
        visit::visit_expr(visitor, expr);
    }
    true
}

// Preserve fallback for implicit Debug/Display calls that could reach a
// workspace formatter when an assertion comes through a parent glob.
pub(super) fn assertion_message(
    visitor: &mut Parsed,
    name: &syn::Ident,
    args: &Punctuated<Expr, Token![,]>,
) {
    if visitor.glob == super::super::imports::Glob::Unknown
        && (*name == "assert" || *name == "debug_assert")
    {
        if args.is_empty() || !args.iter().all(ordinary) {
            visitor.opaque_macro(name);
            visitor.unresolved_read(name);
        }
        visitor
            .formatting
            .message(name.span().start().line, args.iter().skip(1));
    }
}

// Visiting operands alone cannot trace overloaded operators, indexing,
// deref coercions on receivers, or implicit calls inside other macros.
// Only relax fallback for direct expressions, recursively through arguments.
fn ordinary(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(_) | Expr::Path(_) => true,
        Expr::Call(call) => matches!(&*call.func, Expr::Path(_)) && call.args.iter().all(ordinary),
        Expr::Paren(paren) => ordinary(&paren.expr),
        Expr::Reference(reference) => ordinary(&reference.expr),
        Expr::Macro(call) => {
            call.mac.path.is_ident("include_str") || call.mac.path.is_ident("include_bytes")
        }
        _ => false,
    }
}

pub(super) fn feature_cfg(visitor: &mut Parsed, invocation: &syn::Macro) -> bool {
    let Ok(predicate) = syn::parse2::<syn::MetaNameValue>(invocation.tokens.clone()) else {
        return false;
    };
    if !predicate.path.is_ident("feature")
        || !matches!(predicate.value, Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(_), attrs }) if attrs.is_empty())
    {
        return false;
    }
    let path = &invocation.path;
    if path.is_ident("cfg") {
        // Keep expansion inputs until every compiling target proves the binding.
        visitor.unexpanded.macro_call(invocation, visitor.spot());
        true
    } else if path.leading_colon.is_some() && path.segments[0].ident == "std" {
        visitor.std_feature_cfg = true;
        true
    } else {
        false
    }
}
