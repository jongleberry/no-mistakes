use super::super::scope::Handle;
use super::analyze::{expression, named};
use super::Text;
use std::collections::{BTreeMap, HashMap};
use syn::{Expr, ExprLit, Lit, Macro};

pub(super) fn is_format(invocation: &Macro) -> bool {
    invocation.path.segments.last().is_some_and(|segment| {
        matches!(segment.ident.to_string().as_str(), "format" | "format_args")
    })
}

pub(super) fn compose(
    scopes: &[BTreeMap<String, Handle>],
    invocation: &syn::ExprMacro,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Text {
    let Ok(args) = invocation
        .mac
        .parse_body_with(syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated)
    else {
        return Text::unknown();
    };
    let Some(format) = args.first().and_then(literal) else {
        return Text::unknown();
    };
    let arguments = Arguments::new(args.iter().skip(1));
    let mut out = Text::default();
    let mut rest = format.as_str();
    let mut positional = 0usize;
    while !rest.is_empty() {
        let open = rest.find('{');
        let close = rest.find('}');
        match (open, close) {
            (Some(0), _) => {
                rest = &rest[1..];
                if rest.starts_with('{') {
                    append_literal(&mut out, "{");
                    rest = &rest[1..];
                    continue;
                }
                let Some(end) = rest.find('}') else {
                    out.append(Text::unknown());
                    return out;
                };
                out.append(argument(
                    scopes,
                    &arguments,
                    &rest[..end],
                    &mut positional,
                    bindings,
                    locals,
                ));
                rest = &rest[end + 1..];
            }
            (_, Some(0)) => {
                rest = &rest[1..];
                if rest.starts_with('}') {
                    append_literal(&mut out, "}");
                    rest = &rest[1..];
                }
            }
            (Some(at), _) => {
                append_literal(&mut out, &rest[..at]);
                rest = &rest[at..];
            }
            (None, _) => {
                append_literal(&mut out, rest);
                rest = "";
            }
        }
    }
    out
}

fn literal(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => Some(literal.value()),
        _ => None,
    }
}

fn append_literal(text: &mut Text, value: &str) {
    if !value.is_empty() {
        text.append(Text::literal(value));
    }
}

struct Arguments<'a> {
    positional: Vec<&'a Expr>,
    named: HashMap<String, &'a Expr>,
}

impl<'a> Arguments<'a> {
    fn new(expressions: impl Iterator<Item = &'a Expr>) -> Self {
        let mut positional = Vec::new();
        let mut named = HashMap::new();
        for expr in expressions {
            if let Some((name, value)) = named_argument(expr) {
                named.insert(name, value);
            } else {
                positional.push(expr);
            }
        }
        Self { positional, named }
    }

    fn positional(
        &self,
        scopes: &[BTreeMap<String, Handle>],
        index: usize,
        bindings: &crate::prepared::rust_sql::bindings::Bindings,
        locals: &[crate::prepared::rust_sql::bindings::Bindings],
    ) -> Text {
        self.positional
            .get(index)
            .map(|expr| expression(scopes, expr, bindings, locals))
            .unwrap_or_else(Text::unknown)
    }
}

fn named_argument(expr: &Expr) -> Option<(String, &Expr)> {
    let Expr::Assign(assign) = expr else {
        return None;
    };
    let Expr::Path(path) = assign.left.as_ref() else {
        return None;
    };
    let name = path.path.get_ident()?.to_string();
    Some((name, assign.right.as_ref()))
}

fn argument(
    scopes: &[BTreeMap<String, Handle>],
    arguments: &Arguments<'_>,
    spec: &str,
    positional: &mut usize,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Text {
    let (name, format) = spec.split_once(':').unwrap_or((spec, ""));
    let name = name.trim();
    // `.*` takes its precision from the next positional argument, before the value.
    if format.contains(".*") {
        *positional += 1;
    }
    if name.is_empty() {
        let index = *positional;
        *positional += 1;
        return arguments.positional(scopes, index, bindings, locals);
    }
    if let Ok(index) = name.parse::<usize>() {
        return arguments.positional(scopes, index, bindings, locals);
    }
    if name.chars().all(|c| c == '_' || c.is_alphanumeric()) {
        if let Some(expr) = arguments.named.get(name) {
            return expression(scopes, expr, bindings, locals);
        }
        return named(scopes, name);
    }
    Text::unknown()
}
