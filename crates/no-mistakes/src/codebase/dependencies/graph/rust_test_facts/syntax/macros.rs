use super::Parsed;
use syn::parse::{Parse, ParseStream, Parser};
use syn::{visit, Expr, Pat, Token};

pub(super) fn visit(visitor: &mut Parsed, invocation: &syn::Macro) {
    if invocation.path.is_ident("matches") {
        if let Ok(arguments) = syn::parse2::<Matches>(invocation.tokens.clone()) {
            visit::visit_expr(visitor, &arguments.value);
            visit::visit_pat(visitor, &arguments.pattern);
            if let Some(guard) = &arguments.guard {
                visit::visit_expr(visitor, guard);
            }
        }
        return;
    }
    const ASSERTIONS: &[&str] = &[
        "assert",
        "assert_eq",
        "assert_ne",
        "debug_assert",
        "debug_assert_eq",
        "debug_assert_ne",
    ];
    if ASSERTIONS
        .iter()
        .any(|&name| invocation.path.is_ident(name))
    {
        let arguments = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
        if let Ok(expressions) = arguments.parse2(invocation.tokens.clone()) {
            for expression in &expressions {
                visit::visit_expr(visitor, expression);
            }
        }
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
