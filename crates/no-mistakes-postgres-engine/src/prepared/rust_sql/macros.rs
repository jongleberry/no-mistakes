use syn::{parse::ParseStream, Expr, Macro, Result, Token, Type};

/// Outer None denotes an unsupported macro. Inner None denotes an opaque SQL argument.
pub(super) fn argument(name: &str, invocation: &Macro) -> Option<Option<Expr>> {
    let typed = match name {
        "query" | "query_scalar" | "query_unchecked" | "query_scalar_unchecked" => false,
        "query_as" | "query_as_unchecked" => true,
        _ => return None,
    };
    Some(
        invocation
            .parse_body_with(|input: ParseStream<'_>| parse(input, typed))
            .ok(),
    )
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
