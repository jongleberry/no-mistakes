use syn::{parse::ParseStream, Expr, Macro, Result, Token, Type};

/// Outer None denotes an unsupported macro. Inner None denotes an opaque SQL argument.
pub(super) fn argument(name: &str, invocation: &Macro) -> Option<Option<Expr>> {
    let typed = typed(name)?;
    Some(
        invocation
            .parse_body_with(|input: ParseStream<'_>| parse(input, typed))
            .ok(),
    )
}

fn typed(name: &str) -> Option<bool> {
    Some(match name {
        "query" | "query_scalar" | "query_unchecked" | "query_scalar_unchecked" => false,
        "query_as" | "query_as_unchecked" => true,
        _ => return None,
    })
}

fn parse(input: ParseStream<'_>, typed: bool) -> Result<Expr> {
    if typed {
        input.parse::<Type>()?;
        input.parse::<Token![,]>()?;
    }
    let sql = input.parse()?;
    while !input.is_empty() {
        input.parse::<Token![,]>()?;
        if !input.is_empty() {
            input.parse::<Expr>()?;
        }
    }
    Ok(sql)
}

use super::collector::Collector;
use proc_macro2::{Span, TokenTree};
use syn::{
    parse::{discouraged::Speculative, Parse, Parser},
    spanned::Spanned,
    visit::Visit,
};

/// One comma-separated input of a macro: a plain argument, or a `select!`
/// arm (`pattern = future => handler`, or `else => handler`).
pub(super) struct Input {
    pub first: Span,
    pub last: Span,
    /// The expressions the input holds, in source order.
    pub exprs: Vec<Expr>,
    /// The comma after the input, if any.
    pub separator: Option<Span>,
}

/// Splits a macro body into its inputs. The SQL collector and the sibling
/// collector both use it so they agree on where each input starts and ends.
/// `None` when the body is not a comma-separated expression list or a
/// `select!` arm list.
pub(super) fn inputs(invocation: &Macro) -> Option<Vec<Input>> {
    let expressions = invocation
        .parse_body_with(|input: ParseStream<'_>| input.parse_terminated(Expr::parse, Token![,]));
    if let Ok(list) = expressions {
        let inputs = list.into_pairs().map(|pair| {
            let (expr, comma) = pair.into_tuple();
            let span = expr.span();
            Input {
                first: span,
                last: span,
                exprs: vec![expr],
                separator: comma.map(|comma| comma.span()),
            }
        });
        return Some(inputs.collect());
    }
    invocation
        .path
        .segments
        .last()
        .filter(|part| part.ident == "select")?;
    invocation.parse_body_with(select_arms).ok()
}

pub(super) fn visit_inputs(visitor: &mut Collector, invocation: &Macro) {
    if let Some(inputs) = inputs(invocation) {
        for expr in inputs.iter().flat_map(|input| &input.exprs) {
            visitor.visit_expr(expr);
        }
    } else {
        // A macro DSL can obscure argument boundaries. Preserve resolved calls
        // as dynamic without treating arbitrary literals as their SQL.
        let _ = invocation.parse_body_with(|input: ParseStream<'_>| opaque(visitor, input));
    }
}

fn select_arms(input: ParseStream<'_>) -> Result<Vec<Input>> {
    let mut arms = Vec::new();
    while !input.is_empty() {
        let mut exprs = Vec::new();
        let first = if input.peek(Token![else]) {
            input.parse::<Token![else]>()?.span
        } else {
            let pattern = syn::Pat::parse_multi(input)?;
            input.parse::<Token![=]>()?;
            exprs.push(input.parse()?);
            pattern.span()
        };
        input.parse::<Token![=>]>()?;
        let handler: Expr = input.parse()?;
        let last = handler.span();
        exprs.push(handler);
        let separator = input
            .parse::<Option<Token![,]>>()?
            .map(|comma| comma.span());
        arms.push(Input {
            first,
            last,
            exprs,
            separator,
        });
    }
    Ok(arms)
}

fn opaque(visitor: &mut Collector, input: ParseStream<'_>) -> Result<()> {
    while !input.is_empty() {
        let fork = input.fork();
        if let Ok(path) = fork.parse::<syn::ExprPath>() {
            let bang = fork.peek(Token![!]);
            let executor = visitor.resolve(&path.path, bang).filter(|name| {
                if bang {
                    typed(name).is_some()
                } else {
                    fork.peek(syn::token::Paren) && super::function_name(name)
                }
            });
            if let Some(name) = executor {
                visitor.record(name, &path, None);
            }
            input.advance_to(&fork);
        } else if let TokenTree::Group(group) = input.parse()? {
            (|nested: ParseStream<'_>| opaque(visitor, nested)).parse2(group.stream())?;
        }
    }
    Ok(())
}
