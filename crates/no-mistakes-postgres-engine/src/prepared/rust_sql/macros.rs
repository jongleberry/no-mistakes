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

use super::Collector;
use proc_macro2::TokenTree;
use syn::{
    parse::{discouraged::Speculative, Parse, Parser},
    visit::Visit,
};

pub(super) fn visit_inputs(visitor: &mut Collector, invocation: &Macro) {
    let expressions = invocation
        .parse_body_with(|input: ParseStream<'_>| input.parse_terminated(Expr::parse, Token![,]));
    let args = expressions
        .ok()
        .map(|args| args.into_iter().collect())
        .or_else(|| {
            invocation
                .path
                .segments
                .last()
                .filter(|part| part.ident == "select")?;
            invocation.parse_body_with(select_arms).ok()
        });
    if let Some(args) = args {
        for arg in args {
            visitor.visit_expr(&arg);
        }
    } else {
        // A macro DSL can obscure argument boundaries. Preserve resolved calls
        // as dynamic without treating arbitrary literals as their SQL.
        let _ = invocation.parse_body_with(|input: ParseStream<'_>| opaque(visitor, input));
    }
}

fn select_arms(input: ParseStream<'_>) -> Result<Vec<Expr>> {
    let mut expressions = Vec::new();
    while !input.is_empty() {
        if input.peek(Token![else]) {
            input.parse::<Token![else]>()?;
        } else {
            syn::Pat::parse_multi(input)?;
            input.parse::<Token![=]>()?;
            expressions.push(input.parse()?);
        }
        input.parse::<Token![=>]>()?;
        expressions.push(input.parse()?);
        input.parse::<Option<Token![,]>>()?;
    }
    Ok(expressions)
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
