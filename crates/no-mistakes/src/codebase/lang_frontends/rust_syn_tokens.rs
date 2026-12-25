use super::{format_captures, RefVisitor};
use proc_macro2::{TokenStream, TokenTree};

/// The names and paths inside a macro or an attribute.
impl RefVisitor<'_> {
    pub(super) fn record_token_idents(&mut self, tokens: TokenStream, mut template: Option<usize>) {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let mut idx = 0;
        while idx < trees.len() {
            match &trees[idx] {
                TokenTree::Ident(ident) => {
                    let after_dot = idx.checked_sub(1).and_then(|i| trees.get(i));
                    if matches!(after_dot, Some(TokenTree::Punct(dot)) if dot.as_char() == '.')
                        && matches!(trees.get(idx + 1), Some(TokenTree::Group(_)))
                    {
                        self.method_calls.insert(ident.to_string());
                    }
                    self.record_ident(ident);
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

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}
