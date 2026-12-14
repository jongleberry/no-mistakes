use super::{has_iterator_adapter, RustCollector};
use crate::facts::{DynamoLanguage, DynamoOperationFact};
use syn::Expr;

impl<'a> RustCollector<'a> {
    pub(super) fn lookup_local_builder(&self, name: &str) -> Option<(DynamoOperationFact, bool)> {
        for scope in self.local_builder_scopes.iter().rev() {
            if let Some(entry) = scope.get(name) {
                return entry.clone();
            }
        }
        None
    }

    pub(super) fn bind_local_builder(
        &mut self,
        name: String,
        entry: Option<(DynamoOperationFact, bool)>,
    ) {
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
            let built = self.build_chain_fact(base, &chain);
            self.bind_local_builder(name.to_owned(), Some((built, is_pag)));
            return true;
        }
        if let Expr::Path(p) = root {
            if let Some(id) = p.path.get_ident() {
                if let Some((saved, saved_pag)) = self.lookup_local_builder(&id.to_string()) {
                    let built = self.build_chain_fact(saved, &chain);
                    self.bind_local_builder(name.to_owned(), Some((built, saved_pag || is_pag)));
                    return true;
                }
            }
        }
        false
    }
}
