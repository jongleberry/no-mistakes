use super::{has_cfg_test, has_test_attr, Scanner};
use proc_macro2::Delimiter;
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
            self.visit_groups(tokens);
        }
    }

    pub(super) fn with_function_scope(&mut self, visit_body: impl FnOnce(&mut Self)) {
        let prev_locals = std::mem::take(&mut self.locals);
        let prev_cmds = std::mem::take(&mut self.commands);
        visit_body(self);
        for track in std::mem::take(&mut self.commands).into_values() {
            self.emit_analyzer(&track);
        }
        self.locals = prev_locals;
        self.commands = prev_cmds;
    }

    fn visit_groups(&mut self, tokens: TokenStream) {
        let outer = self.in_test;
        let mut hash = None;
        let mut attributed = false;
        for token in tokens {
            let preceding = hash.take();
            match token {
                TokenTree::Punct(p) if p.as_char() == '#' => hash = Some(TokenTree::Punct(p)),
                TokenTree::Group(group) => {
                    if group.delimiter() == Delimiter::Bracket {
                        let attr = preceding
                            .into_iter()
                            .chain([TokenTree::Group(group.clone())])
                            .collect();
                        if let Ok(attrs) = syn::Attribute::parse_outer.parse2(attr) {
                            attributed |= has_test_attr(&attrs) || has_cfg_test(&attrs);
                            self.in_test |= attributed;
                        }
                    }
                    if attributed && group.delimiter() == Delimiter::Brace {
                        self.with_function_scope(|scanner| scanner.visit_tokens(group.stream()));
                    } else {
                        self.visit_tokens(group.stream());
                    }
                    // Strategy parameters precede the body. Keep the attribute
                    // through them, but never carry it into a sibling item.
                    if group.delimiter() == Delimiter::Brace {
                        attributed = false;
                        self.in_test = outer;
                    }
                }
                TokenTree::Punct(p) if p.as_char() == ';' => {
                    attributed = false;
                    self.in_test = outer;
                }
                _ => {}
            }
        }
        self.in_test = outer;
    }
}
