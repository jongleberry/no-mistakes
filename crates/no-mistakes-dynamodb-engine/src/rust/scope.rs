use super::bindings::collect_pat_idents;
use super::{has_iterator_adapter, RustCollector};
use crate::facts::{DynamoLanguage, DynamoOperationFact};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use syn::{Expr, FnArg, Signature};

#[derive(Clone, Default)]
pub(super) struct BuilderAccum {
    pub(super) request_item_tables: BTreeMap<String, Option<usize>>,
    pub(super) dynamic_request_items: bool,
    pub(super) dynamic_transact_items: bool,
}

pub(super) type LocalBuilderEntry = (DynamoOperationFact, bool, BuilderAccum);

impl<'a> RustCollector<'a> {
    pub(super) fn push_block_scopes(&mut self) {
        self.local_builder_scopes.push(FxHashMap::default());
        self.local_vec_scopes.push(FxHashMap::default());
        self.client_var_scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_block_scopes(&mut self) {
        self.local_builder_scopes.pop();
        self.local_vec_scopes.pop();
        self.client_var_scopes.pop();
    }

    pub(super) fn bind_local_vec(&mut self, name: String, len: Option<usize>) {
        if let Some(scope) = self.local_vec_scopes.last_mut() {
            scope.insert(name, len);
        }
    }

    pub(super) fn bind_client_var(&mut self, name: String, is_client: bool) {
        if let Some(scope) = self.client_var_scopes.last_mut() {
            scope.insert(name, is_client);
        }
    }

    pub(super) fn lookup_client_var(&self, name: &str) -> bool {
        for scope in self.client_var_scopes.iter().rev() {
            if let Some(&is_client) = scope.get(name) {
                return is_client;
            }
        }
        false
    }

    pub(super) fn is_dynamo_client_receiver(&self, expr: &Expr) -> bool {
        self.client_ctx
            .is_dynamo_client_expr(expr, &|name| self.lookup_client_var(name))
    }

    pub(super) fn bind_fn_params(&mut self, sig: &Signature) {
        for arg in &sig.inputs {
            if let FnArg::Typed(pt) = arg {
                let is_client = self.client_ctx.is_dynamo_client_type(&pt.ty);
                let mut idents = Vec::new();
                collect_pat_idents(&pt.pat, &mut idents);
                for ident in idents {
                    self.bind_client_var(ident.clone(), is_client);
                    self.bind_local_vec(ident.clone(), None);
                    self.bind_local_builder(ident, None);
                }
            }
        }
    }

    pub(super) fn with_fn_scopes(
        &mut self,
        sig: &Signature,
        block_span: proc_macro2::Span,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let prev_fn = self.current_fn.clone();
        let prev_builders =
            std::mem::replace(&mut self.local_builder_scopes, vec![FxHashMap::default()]);
        let prev_vecs = std::mem::replace(&mut self.local_vec_scopes, vec![FxHashMap::default()]);
        let prev_clients =
            std::mem::replace(&mut self.client_var_scopes, vec![FxHashMap::default()]);
        self.current_fn = Some(sig.ident.to_string());
        self.bind_fn_params(sig);
        self.fn_bodies
            .push((block_span.start().line, block_span.end().line));
        walk_fn(self);
        self.fn_bodies.pop();
        self.local_builder_scopes = prev_builders;
        self.local_vec_scopes = prev_vecs;
        self.client_var_scopes = prev_clients;
        self.current_fn = prev_fn;
    }

    pub(super) fn lookup_local_builder(&self, name: &str) -> Option<LocalBuilderEntry> {
        for scope in self.local_builder_scopes.iter().rev() {
            if let Some(entry) = scope.get(name) {
                return entry.clone();
            }
        }
        None
    }

    pub(super) fn bind_local_builder(&mut self, name: String, entry: Option<LocalBuilderEntry>) {
        if let Some(scope) = self.local_builder_scopes.last_mut() {
            scope.insert(name, entry);
        }
    }

    pub(super) fn try_bind_local_builder(&mut self, name: &str, init: &Expr) -> bool {
        let (root, chain) = super::builder::unwind_method_chain(init);
        if has_iterator_adapter(&chain)
            || chain
                .iter()
                .any(|(m, _, _)| matches!(m.to_string().as_str(), "send" | "collect"))
        {
            return false;
        }
        let is_pag = chain.iter().any(|(m, _, _)| *m == "into_paginator");
        if self.is_dynamo_client_receiver(root) {
            if let Some((op, line)) = chain.iter().find_map(|(m, _, l)| {
                super::builder::map_method_op(&m.to_string()).map(|op| (op, *l))
            }) {
                let base = DynamoOperationFact::new(
                    DynamoLanguage::Rust,
                    self.rel_path.to_owned(),
                    line,
                    op,
                );
                let (built, accum) = self.build_chain_fact(base, BuilderAccum::default(), &chain);
                self.bind_local_builder(name.to_owned(), Some((built, is_pag, accum)));
                return true;
            }
        }
        if let Expr::Path(p) = root {
            if let Some(id) = p.path.get_ident() {
                if let Some((saved, saved_pag, accum)) = self.lookup_local_builder(&id.to_string())
                {
                    let (built, accum) = self.build_chain_fact(saved, accum, &chain);
                    self.bind_local_builder(
                        name.to_owned(),
                        Some((built, saved_pag || is_pag, accum)),
                    );
                    return true;
                }
            }
        }
        false
    }
}
