//! `serde_json::json!` bodies: objects, arrays and expression values.

use super::{Node, Parsed};
use syn::parse::ParseStream;
use syn::{bracketed, token, Expr, Token};

pub(super) fn parse(input: ParseStream<'_>) -> syn::Result<Parsed> {
    let mut parsed = Parsed::default();
    value(input, &mut parsed)?;
    Ok(parsed)
}

fn value(input: ParseStream<'_>, out: &mut Parsed) -> syn::Result<()> {
    if input.peek(token::Brace) {
        let content;
        syn::braced!(content in input);
        while !content.is_empty() {
            out.nodes.push(Node::Expr(content.parse()?));
            content.parse::<Token![:]>()?;
            value(&content, out)?;
            if !content.is_empty() {
                content.parse::<Token![,]>()?;
            }
        }
    } else if input.peek(token::Bracket) {
        let content;
        bracketed!(content in input);
        while !content.is_empty() {
            value(&content, out)?;
            if !content.is_empty() {
                content.parse::<Token![,]>()?;
            }
        }
    } else {
        out.nodes.push(Node::Expr(input.parse::<Expr>()?));
    }
    Ok(())
}
