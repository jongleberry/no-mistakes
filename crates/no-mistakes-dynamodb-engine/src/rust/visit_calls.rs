use super::bindings::{collect_pat_idents, has_iterator_adapter};
use super::builder::{map_method_op, unwind_method_chain};
use super::scope::BuilderAccum;
use super::RustCollector;
use crate::facts::{DynamoLanguage, DynamoOpKind, DynamoOperationFact};
use syn::visit::Visit;
use syn::{Expr, Local, Pat};

impl RustCollector<'_> {
    pub(super) fn visit_send_collect(&mut self, expr: &Expr) -> bool {
        let Expr::MethodCall(mc) = expr else {
            return false;
        };
        let terminal = mc.method.to_string();
        if !matches!(terminal.as_str(), "send" | "collect") {
            return false;
        }
        let is_collect = terminal == "collect";
        let (root, chain) = unwind_method_chain(expr);
        if has_iterator_adapter(&chain) {
            return false;
        }
        let Some((built, paginator, accum)) = self.resolve_builder(root, &chain) else {
            return false;
        };
        if is_collect && !paginator {
            return false;
        }
        if built.operation == DynamoOpKind::Unknown {
            self.unresolved_send_lines
                .push(mc.method.span().start().line);
        } else if accum.indexes.len() > 1 && built.table.known().is_some() {
            for target in accum.indexes {
                let mut alternative = built.clone();
                alternative.consistent_read = target.mode;
                alternative.consistent_read_uncertain = target.mode_uncertain;
                alternative.index_name = target.index;
                alternative.index_name_specified = target.specified;
                alternative.index_name_uncertain = target.uncertain;
                self.finish_fact(alternative, &chain, paginator, accum.cursor.clone());
            }
        } else {
            self.finish_fact(built, &chain, paginator, accum.cursor);
        }
        self.visit_chain_subexprs(root, &chain);
        true
    }

    fn visit_chain_subexprs(&mut self, root: &Expr, chain: &[(&syn::Ident, Vec<&Expr>, usize)]) {
        let prev_ret = self.in_return_position;
        self.in_return_position = false;
        if !matches!(root, Expr::Path(_)) {
            self.visit_expr(root);
        }
        for (_, args, _) in chain {
            for arg in args {
                self.visit_expr(arg);
            }
        }
        self.in_return_position = prev_ret;
    }

    pub(super) fn visit_wrapper_call(&mut self, expr: &Expr) -> bool {
        let Expr::Call(call) = expr else {
            return false;
        };
        let Expr::Path(p) = &*call.func else {
            return false;
        };
        let Some(ident) = p.path.get_ident() else {
            return false;
        };
        let name = ident.to_string();
        let op = self.wrapper_ops.get(&name).copied().or_else(|| {
            self.custom_wrappers
                .contains(&name)
                .then_some(DynamoOpKind::Unknown)
        });
        let Some(op) = op else {
            return false;
        };
        let mut fact = DynamoOperationFact::new(
            DynamoLanguage::Rust,
            self.rel_path.to_owned(),
            ident.span().start().line,
            op,
        );
        fact.judged_at_definition = self.calls_judged_fn(&name, &call.func);
        fact.in_loop = self.loop_depth > 0;
        fact.via_wrapper = Some(name);
        self.finish_fact(fact, &[], false, None);
        let prev_ret = self.in_return_position;
        self.in_return_position = false;
        for arg in &call.args {
            self.visit_expr(arg);
        }
        self.in_return_position = prev_ret;
        true
    }

    pub(super) fn handle_local(&mut self, node: &Local) {
        let init_expr = node.init.as_ref().map(|i| &*i.expr);
        let is_client = self.pat_is_dynamo_client(&node.pat, init_expr);
        let pat_struct = self.pat_struct_type(&node.pat, init_expr);
        let mut idents = Vec::new();
        collect_pat_idents(&node.pat, &mut idents);
        let single_ident = (idents.len() == 1).then(|| idents[0].clone());
        let vec_len = init_expr.and_then(super::builder_batch::count_vec_expr);
        let builder = if single_ident.is_some() && matches!(&node.pat, Pat::Ident(_) | Pat::Type(_))
        {
            init_expr.and_then(|init| self.eval_local_builder(init))
        } else {
            None
        };
        let pending = single_ident
            .as_ref()
            .and_then(|_| init_expr.and_then(|expr| self.future_writes(expr)));
        if let Some(init) = &node.init {
            if builder.is_none() && pending.is_none() {
                self.visit_expr(&init.expr);
            } else if builder.is_some() {
                let (root, chain) = unwind_method_chain(&init.expr);
                self.visit_chain_subexprs(root, &chain);
            }
            if let Some((_, diverge)) = &init.diverge {
                self.push_block_scopes();
                self.visit_expr(diverge);
                self.take_branch();
            }
        }
        syn::visit::visit_pat(self, &node.pat);
        for name in &idents {
            let is_single = single_ident.as_ref() == Some(name);
            self.bind_client_var(name.clone(), is_single && is_client);
            self.bind_var_struct(
                name.clone(),
                is_single.then(|| pat_struct.clone()).flatten(),
            );
            self.bind_local_vec(name.clone(), is_single.then_some(vec_len).flatten());
            self.bind_local_builder(name.clone(), is_single.then(|| builder.clone()).flatten());
        }
        if let (Some(name), Some(writes)) = (single_ident, pending) {
            self.bind_future(name, writes);
        }
    }

    pub(super) fn eval_local_builder(
        &self,
        init: &Expr,
    ) -> Option<super::scope::LocalBuilderEntry> {
        let (root, chain) = unwind_method_chain(init);
        if has_iterator_adapter(&chain)
            || chain
                .iter()
                .any(|(m, _, _)| matches!(m.to_string().as_str(), "send" | "collect"))
        {
            return None;
        }
        self.resolve_builder(root, &chain)
    }

    fn resolve_builder(
        &self,
        root: &Expr,
        chain: &[super::builder::ChainStep<'_>],
    ) -> Option<super::scope::LocalBuilderEntry> {
        let is_pag = chain.iter().any(|(m, _, _)| *m == "into_paginator");
        if let Some((at, op, line)) = chain
            .iter()
            .enumerate()
            .filter(|(_, (_, args, _))| args.is_empty())
            .find_map(|(at, (m, _, l))| map_method_op(&m.to_string()).map(|op| (at, op, *l)))
        {
            // Preserve an unverified builder across assignments until a terminal send.
            let kind = if self.is_bound_client(root) || self.is_static_client(root, &chain[..at]) {
                op
            } else {
                DynamoOpKind::Unknown
            };
            let base = DynamoOperationFact::new(
                DynamoLanguage::Rust,
                self.rel_path.to_owned(),
                line,
                kind,
            );
            let (built, accum) = self.build_chain_fact(base, BuilderAccum::default(), chain);
            return Some((built, is_pag, accum));
        }
        let Expr::Path(p) = root else { return None };
        let (saved, saved_pag, accum) =
            self.lookup_local_builder(&p.path.get_ident()?.to_string())?;
        let (built, accum) = self.build_chain_fact(saved, accum, chain);
        Some((built, saved_pag || is_pag, accum))
    }
}
