//! `tokio::select!` bodies. Each branch is one decision, a precondition guard
//! is another, and the `else` branch adds none; futures, guards and handlers
//! are scored as ordinary expressions.

use super::{Node, Parsed};
use syn::parse::ParseStream;
use syn::{token, Expr, ExprBlock, Pat, Token};

pub(super) fn parse(input: ParseStream<'_>) -> syn::Result<Parsed> {
    let mut parsed = Parsed::default();
    if input.peek(syn::Ident) && input.peek2(Token![;]) {
        let biased: syn::Ident = input.parse()?;
        if biased != "biased" {
            return Err(syn::Error::new(biased.span(), "unknown select option"));
        }
        input.parse::<Token![;]>()?;
    }
    if input.is_empty() {
        return Err(input.error("select needs a branch"));
    }
    let mut seen_else = false;
    while !input.is_empty() {
        if seen_else {
            return Err(input.error("select `else` must be the last branch"));
        }
        seen_else = branch(input, &mut parsed)?;
    }
    Ok(parsed)
}

fn branch(input: ParseStream<'_>, out: &mut Parsed) -> syn::Result<bool> {
    let is_else = input.peek(Token![else]);
    if is_else {
        input.parse::<Token![else]>()?;
    } else {
        out.decisions += 1;
        out.nodes
            .push(Node::Pat(Pat::parse_multi_with_leading_vert(input)?));
        input.parse::<Token![=]>()?;
        out.nodes.push(Node::Expr(input.parse()?));
        if input.peek(Token![,]) && input.peek2(Token![if]) {
            input.parse::<Token![,]>()?;
            input.parse::<Token![if]>()?;
            out.decisions += 1;
            out.nodes.push(Node::Expr(input.parse()?));
        }
    }
    input.parse::<Token![=>]>()?;
    if input.peek(token::Brace) && !block_continues(input) {
        let block: ExprBlock = input.parse()?;
        out.nodes.push(Node::Expr(Expr::Block(block)));
        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
        }
    } else {
        out.nodes.push(Node::Expr(input.parse()?));
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    Ok(is_else)
}

/// A block handler followed by `.call()` or `?` is one expression.
fn block_continues(input: ParseStream<'_>) -> bool {
    let fork = input.fork();
    fork.parse::<ExprBlock>().is_ok() && (fork.peek(Token![.]) || fork.peek(Token![?]))
}
