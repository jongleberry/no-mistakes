use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprLit, Lit, Macro, Token};

pub(super) fn produce_topics(source: &str) -> Vec<String> {
    let mut visitor = Records::default();
    if let Ok(file) = syn::parse_file(source) {
        visitor.visit_file(&file);
    } else if let Ok(expr) = syn::parse_str::<Expr>(source) {
        visitor.visit_expr(&expr);
    }
    visitor.topics
}

#[derive(Default)]
struct Records {
    topics: Vec<String>,
}

impl<'ast> Visit<'ast> for Records {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Some(topic) = record_topic(call) {
            self.topics.push(topic);
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        macro_topics(invocation.tokens.clone(), &mut self.topics);
    }
}

fn record_topic(call: &ExprCall) -> Option<String> {
    let Expr::Path(callee) = call.func.as_ref() else {
        return None;
    };
    let mut segments = callee.path.segments.iter().rev();
    if segments.next()?.ident != "to" || !record_name(&segments.next()?.ident) {
        return None;
    }
    literal_topic(call.args.first()?)
}

fn record_name(name: &proc_macro2::Ident) -> bool {
    name == "FutureRecord" || name == "BaseRecord"
}

fn literal_topic(value: &Expr) -> Option<String> {
    let Expr::Lit(ExprLit {
        lit: Lit::Str(literal),
        ..
    }) = value
    else {
        return None;
    };
    let token = literal.token().to_string();
    let body = token.split_once('"')?.1.rsplit_once('"')?.0;
    (!body.is_empty() && !body.contains(['\n', '\r'])).then(|| body.to_string())
}

fn macro_topics(tokens: TokenStream, topics: &mut Vec<String>) {
    let tokens: Vec<_> = tokens.into_iter().collect();
    for window in tokens.windows(5) {
        if let Some(topic) = macro_record_topic(window) {
            topics.push(topic);
        }
    }
    for token in tokens {
        if let TokenTree::Group(group) = token {
            macro_topics(group.stream(), topics);
        }
    }
}

fn macro_record_topic(tokens: &[TokenTree]) -> Option<String> {
    let [TokenTree::Ident(record), TokenTree::Punct(left), TokenTree::Punct(right), TokenTree::Ident(method), TokenTree::Group(arguments)] =
        tokens
    else {
        return None;
    };
    if !record_name(record)
        || left.as_char() != ':'
        || left.spacing() != proc_macro2::Spacing::Joint
        || right.as_char() != ':'
        || method != "to"
        || arguments.delimiter() != Delimiter::Parenthesis
    {
        return None;
    }
    let args = Punctuated::<Expr, Token![,]>::parse_terminated
        .parse2(arguments.stream())
        .ok()?;
    literal_topic(args.first()?)
}

pub(super) fn mask_comments_and_literals(source: &str) -> (String, String) {
    let Ok(tokens) = source.parse::<TokenStream>() else {
        let stripped = super::strip::strip_comments_keep_strings_rust(source);
        let code = super::strip::mask_strings(&stripped);
        return (stripped, code);
    };

    let mut stripped = source.as_bytes().to_vec();
    for byte in &mut stripped {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
    let mut code = stripped.clone();
    restore_tokens(tokens, source, &mut stripped, &mut code);
    (
        String::from_utf8(stripped).expect("comment mask preserves UTF-8"),
        String::from_utf8(code).expect("literal mask preserves UTF-8"),
    )
}

fn restore_tokens(tokens: TokenStream, source: &str, stripped: &mut [u8], code: &mut [u8]) {
    for token in tokens {
        if let TokenTree::Group(group) = token {
            restore_token(group.span_open(), source, stripped, code, false);
            restore_tokens(group.stream(), source, stripped, code);
            restore_token(group.span_close(), source, stripped, code, false);
        } else {
            restore_token(
                token.span(),
                source,
                stripped,
                code,
                matches!(token, TokenTree::Literal(_)),
            );
        }
    }
}

fn restore_token(span: Span, source: &str, stripped: &mut [u8], code: &mut [u8], literal: bool) {
    let range = span.byte_range();
    let text = &source[range.clone()];
    if text.starts_with("//") || text.starts_with("/*") {
        return;
    }
    stripped[range.clone()].copy_from_slice(text.as_bytes());
    if !literal {
        code[range].copy_from_slice(text.as_bytes());
    }
}
