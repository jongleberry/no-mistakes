mod imports;
mod json;
mod select;

use imports::Resolution;
pub(in crate::rust) use imports::{MacroImports, ModuleReader};

use super::RustComplexityCollector;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Expr, Macro, Pat, Token};

/// Syntax the macro body was parsed into; applied only after the whole body parsed.
#[derive(Default)]
pub(super) struct Parsed {
    pub(super) decisions: u32,
    pub(super) nodes: Vec<Node>,
}

pub(super) enum Node {
    Expr(Expr),
    Pat(Pat),
}

impl Parsed {
    fn apply(self, collector: &mut RustComplexityCollector<'_>) {
        for _ in 0..self.decisions {
            collector.bump();
        }
        for node in &self.nodes {
            match node {
                Node::Expr(expression) => collector.visit_expr(expression),
                Node::Pat(pattern) => collector.visit_pat(pattern),
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Known {
    Json,
    Select,
}

fn known(collector: &RustComplexityCollector<'_>, invocation: &Macro) -> Resolution {
    let names: Vec<String> = invocation
        .path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    match names.as_slice() {
        ["serde_json", "json"] => Resolution::Known(Known::Json),
        ["tokio", "select"] => Resolution::Known(Known::Select),
        [name] => {
            let start = invocation.path.span().start();
            let at = (start.line, start.column);
            collector.macro_imports.resolve(name, at)
        }
        _ => Resolution::Unbound,
    }
}

fn parse_known(kind: Known, invocation: &Macro) -> Option<Parsed> {
    let tokens = invocation.tokens.clone();
    match kind {
        Known::Json => json::parse.parse2(tokens).ok(),
        Known::Select => select::parse.parse2(tokens).ok(),
    }
}

pub(super) fn visit_macro_arguments(
    collector: &mut RustComplexityCollector<'_>,
    invocation: &Macro,
) {
    let resolution = known(collector, invocation);
    if let Resolution::Known(kind) = resolution {
        if let Some(parsed) = parse_known(kind, invocation) {
            parsed.apply(collector);
            return;
        }
    }
    if resolution == Resolution::Ambiguous {
        mark_opaque(collector, invocation);
        return;
    }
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

    mark_opaque(collector, invocation);
}

fn mark_opaque(collector: &mut RustComplexityCollector<'_>, invocation: &Macro) {
    let owner = collector.stack.last_mut().map(|frame| {
        frame.incomplete = true;
        (frame.start_line, frame.end_line)
    });
    let macro_span = invocation.span();
    let span = (macro_span.start().line as u32, macro_span.end().line as u32);
    collector.opaque_macros.push(super::super::OpaqueMacro {
        error: syn::Error::new(
            invocation.path.span(),
            "could not analyze Rust macro arguments",
        ),
        owner,
        span,
    });
}
