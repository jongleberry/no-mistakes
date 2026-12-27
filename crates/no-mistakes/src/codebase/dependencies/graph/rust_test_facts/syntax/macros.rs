pub(in super::super) mod conditions;
use super::Parsed;
use syn::parse::{Parse, ParseStream, Parser};
use syn::{visit, Expr, Pat, Token};

/// The macros of the standard library that take no code from another file.
pub(super) const STANDARD: &str = "assert assert_eq assert_ne cfg column compile_error concat dbg \
    debug_assert debug_assert_eq debug_assert_ne env eprint eprintln file format format_args \
    include_bytes include_str line matches module_path option_env panic print println stringify \
    thread_local todo unimplemented unreachable vec write writeln";

pub(super) mod formatting;
pub(in super::super) mod origins;
pub(in super::super) use formatting::{Dispatch, FORMATTING, ROOTS};

pub(super) fn visit(visitor: &mut Parsed, invocation: &syn::Macro) {
    if origins::error_call(visitor, invocation) {
        return;
    }
    // Only complete parses prove that every argument was visited. A path
    // reference to the macro itself says nothing about its expansion.
    if !visit_arguments(visitor, invocation) {
        visitor.opaque_macro(invocation);
        let spot = visitor.spot();
        visitor.unexpanded.macro_call(invocation, spot);
    } else if let Some(name) = invocation.path.get_ident().or_else(|| {
        // Even ::core and ::std can name an explicit extern crate alias.
        let path = &invocation.path;
        let last = path.segments.last()?;
        let first = path.segments.first()?;
        FORMATTING
            .iter()
            .any(|&n| last.ident == n)
            .then_some(&first.ident)
    }) {
        let line = name.span().start().line;
        if invocation.path.leading_colon.is_none() && visitor.glob == super::imports::Glob::Unknown
        {
            // Equality assertions also dispatch to an untraced PartialEq impl.
            if *name == "assert" || *name == "debug_assert" {
                visitor.origins.assertions.get_or_insert(line);
            } else {
                visitor.opaque_macro(invocation);
                visitor.unresolved_read(invocation);
            }
        }
        visitor.macro_names.entry(name.to_string()).or_insert(line);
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
            return true;
        }
        return false;
    }
    if *name == "matches" {
        let Ok(arguments) = syn::parse2::<Matches>(invocation.tokens.clone()) else {
            return false;
        };
        visit::visit_expr(visitor, &arguments.value);
        visitor.with_locals(|visitor| {
            visit::visit_pat(visitor, &arguments.pattern);
            if let Some(guard) = &arguments.guard {
                visit::visit_expr(visitor, guard);
            }
        });
        return true;
    }
    // Preserve the bare-only format! rule. Both pre-2021 panic!(payload)
    // and modern format arguments are expressions, including named assignments.
    if (*name == "format" && !invocation.path.is_ident("format"))
        || *name != "vec"
            && !origins::ASSERTIONS
                .iter()
                .chain(FORMATTING)
                .any(|&known| *name == known)
    {
        return false;
    }
    let arguments = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
    if let Ok(expressions) = arguments.parse2(invocation.tokens.clone()) {
        origins::assertion_message(visitor, name, &expressions);
        visitor.formatting.call(name, expressions.iter());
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
    formatting::check_glob_roots(parsed);
    let shadowed = possible_shadows(parsed)
        .filter_map(|name| parsed.macro_names.get(name).copied())
        .min();
    if let Some(line) = shadowed {
        parsed.unjudgeable_test_macro = true;
        parsed.unresolved_fixture_read = true;
        let kind = conditions::Kind::UnjudgeableMacro;
        parsed.why.note(kind, Some(line));
    }
}

pub(in super::super) fn possible_shadows(parsed: &Parsed) -> impl Iterator<Item = &String> {
    parsed
        .bindings
        .iter()
        .chain(parsed.blocks.iter().flat_map(|b| &b.bindings))
        .map(|b| &b.name)
        .chain(&parsed.macro_defs)
        .chain(formatting::module_names(parsed))
}
