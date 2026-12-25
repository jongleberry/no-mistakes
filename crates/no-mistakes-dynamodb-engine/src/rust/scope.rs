use super::bindings::collect_pat_idents;
use super::RustCollector;
mod branches;
mod completion;
mod exits;
mod futures;
use crate::facts::DynamoOperationFact;
pub(super) use branches::BuilderScope;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use syn::{Expr, FnArg, Pat, Signature};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ReadTarget {
    pub(super) index: crate::facts::StaticValue<String>,
    pub(super) specified: bool,
    pub(super) uncertain: bool,
    pub(super) mode: crate::facts::StaticValue<bool>,
    pub(super) mode_uncertain: bool,
}

impl ReadTarget {
    pub(super) fn from_fact(fact: &DynamoOperationFact) -> Self {
        Self {
            index: fact.index_name.clone(),
            specified: fact.index_name_specified,
            uncertain: fact.index_name_uncertain,
            mode: fact.consistent_read.clone(),
            mode_uncertain: fact.consistent_read_uncertain,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct BuilderAccum {
    pub(super) indexes: std::collections::BTreeSet<ReadTarget>,
    pub(super) cursor: Option<crate::flow_index::Request>,
    pub(super) request_item_tables: BTreeMap<String, Option<usize>>,
    pub(super) dynamic_request_items: bool,
    pub(super) dynamic_transact_items: bool,
    pub(super) dynamic_item: bool,
}

pub(super) type LocalBuilderEntry = (DynamoOperationFact, bool, BuilderAccum);

fn assign_in_scopes<T>(scopes: &mut [FxHashMap<String, Option<T>>], name: &str, value: Option<T>) {
    let last = scopes.len().saturating_sub(1);
    for (idx, scope) in scopes.iter_mut().enumerate().rev() {
        if scope.contains_key(name) {
            scope.insert(name.to_owned(), if idx == last { value } else { None });
            return;
        }
    }
}

impl RustCollector<'_> {
    pub(super) fn push_block_scopes(&mut self) {
        self.local_builder_scopes.push(BuilderScope::default());
        self.local_vec_scopes.push(FxHashMap::default());
        self.client_var_scopes.push(FxHashMap::default());
        self.var_struct_scopes.push(FxHashMap::default());
        self.block_use_scopes.push(super::ImportScope::default());
        self.block_item_scopes.push(Default::default());
    }

    fn pop_other_scopes(&mut self) {
        self.local_vec_scopes.pop();
        self.client_var_scopes.pop();
        self.var_struct_scopes.pop();
        self.block_use_scopes.pop();
        self.block_item_scopes.pop();
    }

    pub(super) fn bind_local_vec(&mut self, name: String, len: Option<usize>) {
        if let Some(scope) = self.local_vec_scopes.last_mut() {
            scope.insert(name, len);
        }
    }

    pub(super) fn assign_local_vec(&mut self, name: &str, len: Option<usize>) {
        assign_in_scopes(&mut self.local_vec_scopes, name, len);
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

    pub(super) fn bind_var_struct(&mut self, name: String, ty: Option<String>) {
        if let Some(scope) = self.var_struct_scopes.last_mut() {
            scope.insert(name, ty);
        }
    }

    pub(super) fn lookup_var_struct(&self, name: &str) -> Option<String> {
        for scope in self.var_struct_scopes.iter().rev() {
            if let Some(entry) = scope.get(name) {
                return entry.clone();
            }
        }
        None
    }

    pub(super) fn is_bound_client(&self, expr: &Expr) -> bool {
        if matches!(expr, Expr::Path(p) if p.path.get_ident().is_some_and(|id| self.custom_wrappers.contains(&id.to_string())))
        {
            return true;
        }
        self.client_ctx.is_dynamo_client_expr(
            expr,
            &|name| self.lookup_client_var(name),
            &self.mod_stack,
            &self.block_use_scopes,
            self.current_impl_type.as_deref(),
            &|name| self.lookup_var_struct(name),
        )
    }

    pub(super) fn shadow_pat(&mut self, pat: &Pat) {
        let mut idents = Vec::new();
        collect_pat_idents(pat, &mut idents);
        for ident in idents {
            self.bind_client_var(ident.clone(), false);
            self.bind_var_struct(ident.clone(), None);
            self.bind_local_vec(ident.clone(), None);
            self.bind_local_builder(ident, None);
        }
    }

    pub(super) fn bind_fn_params(&mut self, sig: &Signature) {
        for arg in &sig.inputs {
            if let FnArg::Typed(pt) = arg {
                let is_client = self.client_ctx.is_dynamo_client_type(
                    &pt.ty,
                    &self.mod_stack,
                    &self.block_use_scopes,
                );
                let struct_ty = self.client_ctx.struct_type_name(
                    &pt.ty,
                    &self.mod_stack,
                    &self.block_use_scopes,
                );
                let mut idents = Vec::new();
                collect_pat_idents(&pt.pat, &mut idents);
                let single = idents.len() == 1;
                for ident in idents {
                    self.bind_client_var(ident.clone(), single && is_client);
                    self.bind_var_struct(
                        ident.clone(),
                        single.then(|| struct_ty.clone()).flatten(),
                    );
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
        let prev_builders = std::mem::replace(
            &mut self.local_builder_scopes,
            vec![BuilderScope::default()],
        );
        let prev_vecs = std::mem::replace(&mut self.local_vec_scopes, vec![FxHashMap::default()]);
        let prev_clients =
            std::mem::replace(&mut self.client_var_scopes, vec![FxHashMap::default()]);
        let prev_structs =
            std::mem::replace(&mut self.var_struct_scopes, vec![FxHashMap::default()]);
        self.block_use_scopes.push(super::ImportScope::default());
        let id = sig.ident.span().byte_range().start;
        self.current_fn = Some((sig.ident.to_string(), id));
        self.bind_fn_params(sig);
        self.fn_bodies
            .push((block_span.start().line, block_span.end().line));
        walk_fn(self);
        self.fn_bodies.pop();
        self.block_use_scopes.pop();
        self.local_builder_scopes = prev_builders;
        self.local_vec_scopes = prev_vecs;
        self.client_var_scopes = prev_clients;
        self.var_struct_scopes = prev_structs;
        self.current_fn = prev_fn;
    }
}
