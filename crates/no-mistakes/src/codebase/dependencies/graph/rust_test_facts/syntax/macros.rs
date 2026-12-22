use super::Parsed;
use syn::parse::{Parse, ParseStream, Parser};
use syn::spanned::Spanned;
use syn::{visit, Expr, Pat, Token};

pub(super) fn visit(visitor: &mut Parsed, invocation: &syn::Macro) {
    // Only complete parses prove that every argument was visited. A path
    // reference to the macro itself says nothing about its expansion.
    let line = invocation.span().start().line;
    if !visit_arguments(visitor, invocation) {
        visitor.unjudgeable_test_macro = true;
        visitor.uncertain(
            super::super::RustUncertaintyKind::UnjudgeableTestMacro,
            line,
        );
    } else if let Some(name) = invocation.path.get_ident() {
        // A glob can shadow only an unqualified call in its lexical scope.
        if visitor.glob == super::imports::Glob::Unknown {
            visitor.unjudgeable_test_macro = true;
            visitor.unresolved_fixture_read = true;
            visitor.uncertain(
                super::super::RustUncertaintyKind::UnresolvedFixtureRead,
                line,
            );
            visitor.uncertain(
                super::super::RustUncertaintyKind::UnjudgeableTestMacro,
                line,
            );
        }
        visitor.record_macro_name(name.to_string(), line);
    }
}

pub(super) fn standard_name(invocation: &syn::Macro) -> Option<&syn::Ident> {
    let mut path = invocation.path.segments.iter();
    let first = path.next()?;
    match path.next() {
        None if invocation.path.leading_colon.is_none() => Some(&first.ident),
        Some(last) if (first.ident == "std" || first.ident == "core") && path.next().is_none() => {
            Some(&last.ident)
        }
        _ => None,
    }
}

fn visit_arguments(visitor: &mut Parsed, invocation: &syn::Macro) -> bool {
    let Some(name) = standard_name(invocation) else {
        return false;
    };
    // The include visitor owns both resolution and uncertainty for these.
    if matches!(
        name.to_string().as_str(),
        "include" | "include_bytes" | "include_str"
    ) {
        return true;
    }
    if *name == "cfg"
        && invocation.path.leading_colon.is_some()
        && invocation
            .path
            .segments
            .first()
            .is_some_and(|s| s.ident == "std")
    {
        let Ok(predicate) = syn::parse2::<syn::MetaNameValue>(invocation.tokens.clone()) else {
            return false;
        };
        if predicate.path.is_ident("feature")
            && matches!(predicate.value, Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(_), attrs }) if attrs.is_empty())
        {
            visitor.std_feature_cfg = true;
            visitor.std_feature_cfg_line = Some(invocation.span().start().line);
            return true;
        }
        return false;
    }
    if *name == "matches" {
        let Ok(arguments) = syn::parse2::<Matches>(invocation.tokens.clone()) else {
            return false;
        };
        visit::visit_expr(visitor, &arguments.value);
        visit::visit_pat(visitor, &arguments.pattern);
        if let Some(guard) = &arguments.guard {
            visit::visit_expr(visitor, guard);
        }
        return true;
    }
    const EXPRESSIONS: &[&str] = &[
        "vec",
        "assert",
        "assert_eq",
        "assert_ne",
        "debug_assert",
        "debug_assert_eq",
        "debug_assert_ne",
    ];
    // Bare format! takes comma-separated expressions, including named assignments.
    // Keep qualified lookalikes opaque and let check_shadowing verify the bare name.
    if !invocation.path.is_ident("format") && !EXPRESSIONS.iter().any(|&known| *name == known) {
        return false;
    }
    let arguments = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
    if let Ok(expressions) = arguments.parse2(invocation.tokens.clone()) {
        for expression in &expressions {
            visit::visit_expr(visitor, expression);
        }
        return true;
    }
    if *name == "vec" {
        if let Ok(repeat) = syn::parse2::<Repeat>(invocation.tokens.clone()) {
            visit::visit_expr(visitor, &repeat.value);
            visit::visit_expr(visitor, &repeat.count);
            return true;
        }
    }
    false
}

struct Repeat {
    value: Expr,
    count: Expr,
}

impl Parse for Repeat {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let value = input.parse()?;
        input.parse::<Token![;]>()?;
        let count = input.parse()?;
        Ok(Self { value, count })
    }
}

struct Matches {
    value: Expr,
    pattern: Pat,
    guard: Option<Expr>,
}

impl Parse for Matches {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let value = input.parse()?;
        input.parse::<Token![,]>()?;
        let pattern = Pat::parse_multi_with_leading_vert(input)?;
        let guard = if input.peek(Token![if]) {
            input.parse::<Token![if]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        let _ = input.parse::<Option<Token![,]>>()?;
        Ok(Self {
            value,
            pattern,
            guard,
        })
    }
}

// Imports can follow a call. Check once after visiting the whole file, including
// block-local bindings, before trusting the standard argument grammar.
pub(super) fn check_shadowing(parsed: &mut Parsed) {
    super::includes_fixtures::check_item_include(parsed);
    let shadowed = parsed.macro_names.iter().find(|(name, _)| {
        parsed
            .bindings
            .iter()
            .map(|b| &b.name)
            .chain(
                parsed
                    .blocks
                    .iter()
                    .flat_map(|b| b.bindings.iter().map(|b| &b.name)),
            )
            .chain(&parsed.macro_defs)
            .any(|binding| binding == name)
    });
    if let Some((_, line)) = shadowed {
        let line = *line;
        parsed.unjudgeable_test_macro = true;
        parsed.unresolved_fixture_read = true;
        parsed.uncertain(
            super::super::RustUncertaintyKind::UnresolvedFixtureRead,
            line,
        );
        parsed.uncertain(
            super::super::RustUncertaintyKind::UnjudgeableTestMacro,
            line,
        );
    }
}
