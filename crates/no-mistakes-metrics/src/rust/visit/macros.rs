use super::RustComplexityCollector;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Expr, Macro, Token};

pub(super) fn visit_macro_arguments(
    collector: &mut RustComplexityCollector<'_>,
    invocation: &Macro,
) {
    let arguments = Punctuated::<Expr, Token![,]>::parse_terminated;
    if let Ok(expressions) = arguments.parse2(invocation.tokens.clone()) {
        for expression in &expressions {
            collector.visit_expr(expression);
        }
        return;
    }

    if invocation
        .path
        .segments
        .last()
        .is_some_and(|segment| segment.ident == "vec")
    {
        let repeat = |input: ParseStream<'_>| -> syn::Result<(Expr, Expr)> {
            let value = input.parse()?;
            input.parse::<Token![;]>()?;
            Ok((value, input.parse()?))
        };
        if let Ok((value, count)) = repeat.parse2(invocation.tokens.clone()) {
            collector.visit_expr(&value);
            collector.visit_expr(&count);
            return;
        }
    }

    if let Some(frame) = collector.stack.last_mut() {
        frame.incomplete = true;
    }
    collector.opaque_macros.push(syn::Error::new(
        invocation.path.span(),
        "could not analyze Rust macro arguments",
    ));
}
