use super::Scanner;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Block, Expr, Token};

impl Scanner<'_> {
    pub(super) fn visit_tokens(&mut self, tokens: TokenStream) {
        if let Ok(exprs) = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(tokens.clone()) {
            for expr in &exprs {
                self.visit_expr(expr);
            }
        } else if let Ok(stmts) = Block::parse_within.parse2(tokens.clone()) {
            self.visit_block(&Block {
                brace_token: Default::default(),
                stmts,
            });
        } else {
            // proptest! parameters use a strategy DSL. Parse the nested Rust
            // groups independently when the enclosing syntax is not Rust.
            for token in tokens {
                if let TokenTree::Group(group) = token {
                    self.visit_tokens(group.stream());
                }
            }
        }
    }
}
