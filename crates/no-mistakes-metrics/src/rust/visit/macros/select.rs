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
    while !input.is_empty() {
        branch(input, &mut parsed)?;
    }
    Ok(parsed)
}

fn branch(input: ParseStream<'_>, out: &mut Parsed) -> syn::Result<()> {
    if input.peek(Token![else]) {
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
    if input.peek(token::Brace) {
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
    Ok(())
}
