use super::super::scope_merge::merge_local_builder;
use super::{LocalBuilderEntry, RustCollector};
use rustc_hash::FxHashMap;

pub(in crate::rust) type Bindings = FxHashMap<String, Option<LocalBuilderEntry>>;

#[derive(Default)]
pub(in crate::rust) struct BuilderScope {
    exits: Option<LoopExits>,
    pub(super) returns: Option<Vec<(bool, Bindings)>>,
    pub(super) futures: FxHashMap<String, super::futures::Effects>,
    pub(super) locals: Bindings,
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
        let scope = self.local_builder_scopes.last_mut().expect("builder scope");
        scope.futures.remove(&name);
        scope.locals.insert(name, entry);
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

fn terminates(block: &syn::Block) -> bool {
    matches!(
        block.stmts.last(),
        Some(syn::Stmt::Expr(
            syn::Expr::Return(_) | syn::Expr::Break(_) | syn::Expr::Continue(_),
            _
        ))
    )
}

impl RustCollector<'_> {
    pub(in crate::rust) fn finish_if(
        &mut self,
        node: &syn::ExprIf,
        left: Bindings,
        right: Bindings,
    ) {
        if terminates(&node.then_branch) {
            self.apply_writes(right);
        } else if node.else_branch.as_ref().is_some_and(
            |(_, other)| matches!(other.as_ref(), syn::Expr::Block(b) if terminates(&b.block)),
        ) {
            self.apply_writes(left);
        } else {
            self.join_builder_branches(left, right);
        }
    }
}

struct LoopExits {
    depth: usize,
    label: Option<syn::Ident>,
    paths: Vec<Bindings>,
}

impl RustCollector<'_> {
    pub(in crate::rust) fn begin_loop(&mut self, node: &syn::ExprLoop) {
        self.push_block_scopes();
        self.local_builder_scopes.last_mut().expect("loop").exits = Some(LoopExits {
            depth: self.loop_depth + 1,
            label: node.label.as_ref().map(|l| l.name.ident.clone()),
            paths: Vec::new(),
        });
    }

    pub(in crate::rust) fn record_break(&mut self, node: &syn::ExprBreak) {
        self.record_exit(Some(node), false);
    }

    pub(in crate::rust) fn record_exit(&mut self, node: Option<&syn::ExprBreak>, residual: bool) {
        let mut writes = Bindings::default();
        // Walk outwards: a nearer write wins, and a declaration hides only
        // writes made inside its lifetime, not earlier writes to the parent.
        for scope in self.local_builder_scopes.iter_mut().rev() {
            writes.retain(|name, _| !scope.locals.contains_key(name));
            for (name, entry) in &scope.writes {
                writes.entry(name.clone()).or_insert_with(|| entry.clone());
            }
            let Some(node) = node else {
                if let Some(paths) = &mut scope.returns {
                    paths.push((residual, writes));
                    return;
                }
                continue;
            };
            if let Some(exits) = &mut scope.exits {
                let target = match &node.label {
                    Some(label) => exits.label.as_ref() == Some(&label.ident),
                    None => exits.depth == self.loop_depth,
                };
                if target {
                    exits.paths.push(writes);
                    return;
                }
            }
        }
    }

    pub(in crate::rust) fn finish_loop(&mut self) {
        let scope = self.local_builder_scopes.last_mut().expect("loop");
        let mut paths = scope.exits.take().expect("loop exits").paths.into_iter();
        self.take_branch();
        // An unconditional loop has no zero-trip exit. A missing write on
        // a real break still inherits the value from before the loop.
        if let Some(mut joined) = paths.next() {
            for path in paths {
                self.push_block_scopes();
                self.join_builder_branches(joined, path);
                joined = self.take_branch();
            }
            self.apply_writes(joined);
        }
    }
}
