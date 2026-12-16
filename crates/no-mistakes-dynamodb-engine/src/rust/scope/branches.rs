use super::super::scope_merge::merge_local_builder;
use super::{LocalBuilderEntry, RustCollector};
use rustc_hash::FxHashMap;

type Bindings = FxHashMap<String, Option<LocalBuilderEntry>>;

#[derive(Default)]
pub(in crate::rust) struct BuilderScope {
    locals: Bindings,
    // Keep writes to outer bindings even if a later let shadows the name.
    writes: Bindings,
}

impl RustCollector<'_> {
    pub(in crate::rust) fn lookup_local_builder(&self, name: &str) -> Option<LocalBuilderEntry> {
        self.local_builder_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.locals.get(name).or_else(|| scope.writes.get(name)))
            .cloned()
            .flatten()
    }

    pub(in crate::rust) fn bind_local_builder(
        &mut self,
        name: String,
        entry: Option<LocalBuilderEntry>,
    ) {
        self.local_builder_scopes
            .last_mut()
            .expect("builder scope")
            .locals
            .insert(name, entry);
    }

    pub(in crate::rust) fn assign_local_builder(
        &mut self,
        name: &str,
        entry: Option<LocalBuilderEntry>,
    ) {
        let scope = self.local_builder_scopes.last_mut().expect("builder scope");
        if let Some(local) = scope.locals.get_mut(name) {
            *local = entry;
        } else {
            scope.writes.insert(name.to_owned(), entry);
        }
    }

    pub(in crate::rust) fn take_branch(&mut self) -> Bindings {
        self.pop_other_scopes();
        self.local_builder_scopes
            .pop()
            .expect("builder scope")
            .writes
    }

    pub(in crate::rust) fn finish_block(&mut self) {
        let writes = self.take_branch();
        self.apply_writes(writes);
    }

    fn apply_writes(&mut self, writes: Bindings) {
        for (name, entry) in writes {
            self.assign_local_builder(&name, entry);
        }
    }

    pub(in crate::rust) fn pop_block_scopes(&mut self) {
        let branch = self.take_branch();
        self.join_builder_branches(branch, Bindings::default());
    }

    // Only a path without a write can carry the incoming builder to the join.
    pub(in crate::rust) fn join_builder_branches(&mut self, left: Bindings, mut right: Bindings) {
        for (name, a) in left {
            let b = right
                .remove(&name)
                .unwrap_or_else(|| self.lookup_local_builder(&name));
            let merged = merge_local_builder(b.as_ref(), a.as_ref());
            self.assign_local_builder(&name, merged);
        }
        for (name, b) in right {
            let a = self.lookup_local_builder(&name);
            let merged = merge_local_builder(a.as_ref(), b.as_ref());
            self.assign_local_builder(&name, merged);
        }
    }
}

fn returns(block: &syn::Block) -> bool {
    matches!(
        block.stmts.last(),
        Some(syn::Stmt::Expr(syn::Expr::Return(_), _))
    )
}

impl RustCollector<'_> {
    pub(in crate::rust) fn finish_if(
        &mut self,
        node: &syn::ExprIf,
        left: Bindings,
        right: Bindings,
    ) {
        if returns(&node.then_branch) {
            self.apply_writes(right);
        } else if node.else_branch.as_ref().is_some_and(
            |(_, other)| matches!(other.as_ref(), syn::Expr::Block(b) if returns(&b.block)),
        ) {
            self.apply_writes(left);
        } else {
            self.join_builder_branches(left, right);
        }
    }
}
