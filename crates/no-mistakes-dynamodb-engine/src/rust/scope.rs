use super::{has_iterator_adapter, RustCollector};
use crate::facts::{DynamoLanguage, DynamoOperationFact};
use std::collections::BTreeMap;
use syn::Expr;

#[derive(Clone, Default)]
pub(super) struct BuilderAccum {
    pub(super) request_item_tables: BTreeMap<String, Option<usize>>,
    pub(super) dynamic_request_items: bool,
    pub(super) dynamic_transact_items: bool,
}

pub(super) type LocalBuilderEntry = (DynamoOperationFact, bool, BuilderAccum);

impl<'a> RustCollector<'a> {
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
        if let Some((op, line)) = chain
            .iter()
            .find_map(|(m, _, l)| super::builder::map_method_op(&m.to_string()).map(|op| (op, *l)))
        {
            let base =
                DynamoOperationFact::new(DynamoLanguage::Rust, self.rel_path.to_owned(), line, op);
            let (built, accum) = self.build_chain_fact(base, BuilderAccum::default(), &chain);
            self.bind_local_builder(name.to_owned(), Some((built, is_pag, accum)));
            return true;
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
