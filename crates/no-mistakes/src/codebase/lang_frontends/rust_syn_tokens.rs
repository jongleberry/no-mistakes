use super::{format_captures, RefVisitor};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::parse::{ParseStream, Parser};

/// The names and paths inside a macro or an attribute.
impl RefVisitor<'_, '_> {
    pub(super) fn record_token_idents(&mut self, tokens: TokenStream, mut template: Option<usize>) {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let mut idx = 0;
        while idx < trees.len() {
            match &trees[idx] {
                TokenTree::Ident(ident) => {
                    let after_dot = idx.checked_sub(1).and_then(|i| trees.get(i));
                    self.record_ident(ident);
                    if matches!(after_dot, Some(TokenTree::Punct(dot)) if dot.as_char() == '.')
                        && is_called(&trees[idx + 1..])
                        && !self.method_calls.contains(&self.path)
                    {
                        self.method_calls.insert(self.path.clone());
                    }
                    while idx + 3 < trees.len()
                        && is_colon(&trees[idx + 1])
                        && is_colon(&trees[idx + 2])
                    {
                        if let TokenTree::Ident(next) = &trees[idx + 3] {
                            self.push_segment(next);
                            idx += 3;
                        } else {
                            break;
                        }
                    }
                    self.finish_path();
                    if matches!(trees.get(idx + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!')
                    {
                        if let Some(TokenTree::Group(group)) = trees.get(idx + 2) {
                            let prev = self.in_opaque;
                            let stream = group.stream();
                            self.in_opaque = prev
                                || !super::opaque::is_parsed_std_macro_dotted(&self.path, &stream);
                            let template = self
                                .path
                                .rsplit('.')
                                .next()
                                .and_then(super::super::use_exports::template_argument);
                            self.record_token_idents(stream, template);
                            self.in_opaque = prev;
                            idx += 2;
                        }
                    }
                }
                TokenTree::Group(group) => {
                    self.record_token_idents(group.stream(), None);
                }
                TokenTree::Punct(p) if p.as_char() == ',' => {
                    template = template.and_then(|i| i.checked_sub(1));
                }
                TokenTree::Literal(lit) if template == Some(0) => {
                    if syn::parse2::<syn::LitStr>(TokenTree::Literal(lit.clone()).into()).is_ok() {
                        self.record_format_captures(
                            &lit.to_string(),
                            lit.span().start().line as u32,
                        );
                    }
                }
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
            idx += 1;
        }
    }

    fn record_format_captures(&mut self, template: &str, line: u32) {
        for (candidate, capture_line) in format_captures::extract_format_captures(template, line) {
            self.record_name(&candidate);
            self.capture_lines.entry(candidate).or_insert(capture_line);
        }
    }
}

/// What follows `.name` calls it: `(…)`, also after `::<…>`.
fn is_called(rest: &[TokenTree]) -> bool {
    match rest.first() {
        Some(TokenTree::Group(group)) => group.delimiter() == Delimiter::Parenthesis,
        Some(_)
            if rest.len() >= 3
                && is_colon(&rest[0])
                && is_colon(&rest[1])
                && matches!(&rest[2], TokenTree::Punct(p) if p.as_char() == '<') =>
        {
            let rest: TokenStream = rest.iter().cloned().collect();
            turbofish_call.parse2(rest).unwrap_or(false)
        }
        _ => false,
    }
}

fn turbofish_call(input: ParseStream<'_>) -> syn::Result<bool> {
    input.parse::<syn::AngleBracketedGenericArguments>()?;
    let called = input.peek(syn::token::Paren);
    input.parse::<TokenStream>()?;
    Ok(called)
}

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}
