use super::flow::name;
use crate::flow_index::FlowIndex;
use syn::visit::Visit;
use syn::{Expr, ExprBlock};

impl FlowIndex {
    pub(super) fn visit_batch_break(&mut self, node: &syn::ExprBreak) {
        if let Some(value) = &node.expr {
            let left = super::bounds::left_loop(self, node);
            self.with_exit(left.is_some(), |flow| {
                flow.visit_expr(value);
                flow.record_break(left);
            });
        }
        let label = node.label.as_ref().map(|label| label.ident.to_string());
        if let Some(paths) = self.batch_paths() {
            paths.break_to(label.as_deref());
        }
    }

    pub(super) fn visit_batch_block(&mut self, expr: &ExprBlock) {
        let Some((paths, label)) = self.batch_paths().zip(expr.label.as_ref()) else {
            self.visit_block(&expr.block);
            return;
        };
        paths.labeled = true;
        paths
            .blocks
            .push((label.name.ident.to_string(), Vec::new()));
        self.visit_block(&expr.block);
        if let Some(paths) = self.batch_paths() {
            let (_, exits) = paths.blocks.pop().expect("labeled block frame");
            paths.join(exits);
        }
    }
}

impl FlowIndex {
    pub(super) fn returned(&mut self, expr: &Expr) {
        let value = match expr {
            Expr::Call(c) if name(&c.func).as_deref() == Some("Ok") => {
                c.args.first().and_then(name)
            }
            _ => name(expr),
        };
        if let Some(response) = value.and_then(|id| self.response(&id)) {
            response.returned = true;
        }
    }
}

impl FlowIndex {
    pub(super) fn finish_rust_loop(&mut self, expr: &Expr) {
        match expr {
            Expr::Loop(l) => {
                super::bounds::finish(self, &l.body, None);
                self.complete_unconditional_child();
            }
            Expr::While(w) => {
                super::bounds::finish(self, &w.body, Some(&w.cond));
                self.complete_child(false, None);
            }
            Expr::ForLoop(f) => {
                super::bounds::finish(self, &f.body, None);
                let nonempty = super::retry_paths::nonempty(&f.expr);
                if nonempty != Some(false) {
                    self.complete_child(
                        nonempty == Some(true),
                        super::retry_paths::direct_target(&f.body).as_deref(),
                    );
                }
            }
            _ => {}
        }
    }
}
