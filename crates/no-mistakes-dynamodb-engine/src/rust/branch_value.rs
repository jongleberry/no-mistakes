//! The builder that an expression evaluates to, also when a `match`, an
//! `if ... else` or a block chooses it.

use super::builder::unwind_method_chain;
use super::builder_scalar::unwrap_paren;
use super::scope::LocalBuilderEntry;
use super::scope_merge::merge_local_builder;
use super::RustCollector;
use syn::visit::Visit;
use syn::{Block, Expr, ExprIf, Stmt};

impl RustCollector<'_> {
    /// Visits the expression once and joins the builders of its paths. A path
    /// that leaves the function or the loop supplies no value.
    pub(super) fn visit_builder_value(&mut self, expr: &Expr) -> Option<LocalBuilderEntry> {
        let mut values = Vec::new();
        self.collect_values(expr, &mut values);
        values
            .into_iter()
            .reduce(|a, b| merge_local_builder(a.as_ref(), b.as_ref()))
            .flatten()
    }

    fn collect_values(&mut self, expr: &Expr, values: &mut Vec<Option<LocalBuilderEntry>>) {
        match unwrap_paren(expr) {
            Expr::If(
                node @ ExprIf {
                    else_branch: Some((_, branch)),
                    ..
                },
            ) => {
                self.visit_condition(node);
                self.collect_block_values(&node.then_branch, values);
                let then_writes = self.take_arm();
                self.push_block_scopes();
                self.collect_values(branch, values);
                let else_writes = self.take_arm();
                self.finish_if(then_writes, else_writes);
            }
            Expr::Match(node) => {
                self.visit_expr(&node.expr);
                for arm in &node.arms {
                    self.push_block_scopes();
                    self.shadow_pat(&arm.pat);
                    self.visit_pat(&arm.pat);
                    self.collect_values(&arm.body, values);
                    self.pop_block_scopes();
                }
            }
            Expr::Block(node) if node.label.is_none() => {
                self.collect_block_values(&node.block, values);
            }
            value => {
                let builder = self.eval_local_builder(value);
                if builder.is_some() {
                    let (root, chain) = unwind_method_chain(value);
                    self.visit_chain_subexprs(root, &chain);
                } else {
                    self.visit_expr(value);
                }
                if !self.stopped() {
                    values.push(builder);
                }
            }
        }
    }

    fn collect_block_values(&mut self, block: &Block, values: &mut Vec<Option<LocalBuilderEntry>>) {
        self.push_item_scopes(block);
        let (stmts, tail) = match block.stmts.split_last() {
            Some((Stmt::Expr(tail, None), stmts)) => (stmts, Some(tail)),
            _ => (block.stmts.as_slice(), None),
        };
        for stmt in stmts {
            if !self.stopped() || matches!(stmt, Stmt::Item(_)) {
                self.visit_stmt(stmt);
            }
        }
        // A block without a tail that supplies a builder can only diverge.
        if let Some(tail) = tail.filter(|_| !self.stopped()) {
            self.collect_values(tail, values);
        }
        self.finish_block();
    }
}
