use super::parse::{ParsedRustFile, RustIdentRef, RustPathRef};
use super::parse_attrs::{collect_use_tree, has_cfg_test, has_non_test_cfg, UseFlags};
use super::parse_bindings::{collect_pat_bindings, lookup_local_shadow};
use super::parse_cfg::declaration_has_non_test_cfg;
use super::parse_refs::RefVisitor;
use proc_macro2::{TokenStream, TokenTree};
use syn::visit::Visit;
use syn::{BinOp, Expr, ExprStruct, ItemMod, ItemUse, Macro, PatStruct, TraitBound, TypePath};

impl RefVisitor<'_> {
    pub(super) fn visit_inline_mod(&mut self, node: &ItemMod) {
        let (pt, pc) = (self.in_cfg_test, self.in_cfg_gated);
        if has_cfg_test(&node.attrs) {
            self.in_cfg_test = true;
        }
        if declaration_has_non_test_cfg(&node.attrs) {
            self.in_cfg_gated = true;
        }
        if let Some((_, items)) = &node.content {
            let saved_scope = std::mem::take(&mut self.scope);
            let name = if self.block_depth > 0 {
                format!("{}#{}", node.ident, self.next_scope)
            } else {
                node.ident.to_string()
            };
            self.mod_path.push(name);
            for item in items {
                self.visit_item(item);
            }
            self.mod_path.pop();
            self.scope = saved_scope;
        }
        (self.in_cfg_test, self.in_cfg_gated) = (pt, pc);
    }

    pub(super) fn visit_cond_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Let(el) => {
                self.visit_expr(&el.expr);
                self.visit_pat(&el.pat);
                if let Some(frame) = self.locals.last_mut() {
                    collect_pat_bindings(&el.pat, frame);
                }
            }
            Expr::Binary(eb) if matches!(eb.op, BinOp::And(_)) => {
                self.visit_cond_expr(&eb.left);
                self.visit_cond_expr(&eb.right);
            }
            Expr::Paren(ep) => self.visit_cond_expr(&ep.expr),
            Expr::Group(eg) => self.visit_cond_expr(&eg.expr),
            _ => self.visit_expr(expr),
        }
    }

    pub(super) fn visit_use_in_block(&mut self, node: &ItemUse) {
        if self.block_depth == 0 {
            return;
        }
        let flags = UseFlags {
            is_reexport: false,
            in_cfg_test: self.in_cfg_test || has_cfg_test(&node.attrs),
            is_cfg_gated: self.in_cfg_gated || has_non_test_cfg(&node.attrs),
        };
        collect_use_tree(
            &node.tree,
            &self.mod_path,
            &self.scope,
            &mut Vec::new(),
            flags,
            self.out,
        );
    }

    pub(super) fn visit_type_path_node(&mut self, node: &TypePath) {
        if let Some(qself) = &node.qself {
            self.visit_qself(qself);
        }
        self.visit_type_positioned_path(&node.path);
    }

    pub(super) fn visit_trait_bound_node(&mut self, node: &TraitBound) {
        if let Some(lt) = &node.lifetimes {
            self.visit_bound_lifetimes(lt);
        }
        self.visit_type_positioned_path(&node.path);
    }

    pub(super) fn visit_expr_struct_node(&mut self, node: &ExprStruct) {
        if let Some(qself) = &node.qself {
            self.visit_qself(qself);
        }
        self.visit_type_positioned_path(&node.path);
        for f in &node.fields {
            self.visit_field_value(f);
        }
        if let Some(rest) = &node.rest {
            self.visit_expr(rest);
        }
    }

    pub(super) fn visit_pat_struct_node(&mut self, node: &PatStruct) {
        if let Some(qself) = &node.qself {
            self.visit_qself(qself);
        }
        self.visit_type_positioned_path(&node.path);
        for f in &node.fields {
            self.visit_field_pat(f);
        }
    }

    pub(super) fn visit_macro_node(&mut self, node: &Macro) {
        if node.path.is_ident("include") && !self.in_cfg_test {
            let line = node
                .path
                .segments
                .first()
                .map_or(1, |s| s.ident.span().start().line.max(1));
            self.out.unanalyzable.push((
                line,
                "Rust include!() macro prevents static proof of production consumers".to_owned(),
            ));
        }
        scan_tokens(
            node.tokens.clone(),
            &self.mod_path,
            &self.scope,
            &self.locals,
            self.in_cfg_test,
            self.out,
        );
    }
}

pub(super) fn scan_tokens(
    stream: TokenStream,
    mod_path: &[String],
    scope: &[usize],
    locals: &[Vec<(String, bool)>],
    in_cfg_test: bool,
    out: &mut ParsedRustFile,
) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            TokenTree::Group(g) => {
                scan_tokens(g.stream(), mod_path, scope, locals, in_cfg_test, out);
                i += 1;
            }
            TokenTree::Ident(id) => {
                let mut segs = vec![id.to_string()];
                let mut j = i + 1;
                while j + 2 < tokens.len() && is_colon(&tokens[j]) && is_colon(&tokens[j + 1]) {
                    if let TokenTree::Ident(next) = &tokens[j + 2] {
                        segs.push(next.to_string());
                        j += 3;
                    } else {
                        break;
                    }
                }
                if segs.len() >= 2 {
                    out.path_refs.push(RustPathRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        segments: segs,
                        in_cfg_test,
                    });
                } else {
                    let name = segs.remove(0);
                    let local_shadow = lookup_local_shadow(locals, &name);
                    out.ident_refs.push(RustIdentRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        name,
                        in_cfg_test,
                        local_shadow,
                        ns: None,
                        is_pat_ident: false,
                    });
                }
                i = j;
            }
            _ => i += 1,
        }
    }
}

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}
