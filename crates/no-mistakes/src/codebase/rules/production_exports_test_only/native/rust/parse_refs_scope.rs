use super::parse::{RustIdentRef, RustPathRef};
use super::parse_attrs::is_test_item;
use super::parse_bindings::{collect_fn_arg_bindings, collect_pat_bindings};
use super::parse_refs::RefVisitor;
use syn::visit::Visit;
use syn::{Attribute, BinOp, Block, Expr, Path, Signature};

impl RefVisitor<'_> {
    pub(super) fn is_local_bound(&self, name: &str) -> bool {
        self.locals.iter().any(|frame| frame.iter().any(|n| n == name))
    }

    pub(super) fn record_path(&mut self, node: &Path, check_locals: bool) {
        let segs: Vec<String> = node.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() >= 2 {
            self.out.path_refs.push(RustPathRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                segments: segs,
                in_cfg_test: self.in_cfg_test,
            });
        } else if let [ident] = segs.as_slice() {
            self.out.ident_refs.push(RustIdentRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                name: ident.clone(),
                in_cfg_test: self.in_cfg_test,
                shadowed_by_local: check_locals && self.is_local_bound(ident),
            });
        }
    }

    pub(super) fn visit_fn_like<'ast>(
        &mut self,
        attrs: &'ast [Attribute],
        sig: &'ast Signature,
        body: Option<&'ast Block>,
    ) {
        let prev = self.in_cfg_test;
        if is_test_item(attrs) {
            self.in_cfg_test = true;
        }
        for attr in attrs {
            self.visit_attribute(attr);
        }
        self.visit_signature(sig);
        if let Some(block) = body {
            let mut params = Vec::new();
            collect_fn_arg_bindings(&sig.inputs, &mut params);
            self.locals.push(params);
            self.visit_block(block);
            self.locals.pop();
        }
        self.in_cfg_test = prev;
    }

    pub(super) fn visit_cond_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Let(el) => {
                for attr in &el.attrs {
                    self.visit_attribute(attr);
                }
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
}
