use super::branches::Bindings;
use super::RustCollector;
use syn::{visit::Visit, Expr};

pub(super) struct LoopExits {
    depth: Option<usize>,
    label: Option<syn::Ident>,
    paths: Vec<Bindings>,
    back_edges: Vec<Bindings>,
}

impl RustCollector<'_> {
    pub(in crate::rust) fn begin_loop(&mut self, label: Option<&syn::Label>, block: bool) {
        self.push_block_scopes();
        self.local_builder_scopes.last_mut().expect("loop").exits = Some(LoopExits {
            depth: (!block).then_some(self.loop_depth + 1),
            label: label.map(|l| l.name.ident.clone()),
            paths: Vec::new(),
            back_edges: Vec::new(),
        });
    }

    // The outer option selects a loop exit vs a function return. A loop
    // exit without a label targets the innermost loop, never a block.
    pub(in crate::rust) fn record_exit(
        &mut self,
        target: Option<Option<&syn::Lifetime>>,
        residual: bool,
    ) {
        let mut writes = Bindings::default();
        for scope in self.local_builder_scopes.iter_mut().rev() {
            writes.retain(|name, _| !scope.locals.contains_key(name));
            for (name, entry) in &scope.writes {
                writes.entry(*name).or_insert_with(|| entry.clone());
            }
            let Some(label) = target else {
                if let Some(paths) = &mut scope.returns {
                    paths.push((residual, writes));
                    return;
                }
                continue;
            };
            if let Some(exits) = &mut scope.exits {
                let matches = match label {
                    Some(label) => exits.label.as_ref() == Some(&label.ident),
                    None => exits.depth == Some(self.loop_depth),
                };
                if matches {
                    if residual {
                        exits.back_edges.push(writes);
                    } else {
                        exits.paths.push(writes);
                    }
                    return;
                }
            }
        }
    }

    pub(in crate::rust) fn walk_while(&mut self, node: &syn::ExprWhile) {
        let (test, pat) = match &*node.cond {
            Expr::Let(binding) => (&*binding.expr, Some(&binding.pat)),
            expr => (expr, None),
        };
        let start = self.operations.len();
        self.visit_expr(test);
        let end = self.operations.len();
        let scope = self.local_builder_scopes.last().expect("while");
        let first = scope.writes.clone();
        let diverged = scope.stopped;
        let constant = match test {
            Expr::Lit(lit) => match &lit.lit {
                syn::Lit::Bool(flag) => Some(flag.value),
                _ => None,
            },
            _ => None,
        };
        if !diverged && constant != Some(false) {
            if let Some(pat) = pat {
                self.shadow_pat(pat);
            } else {
                self.shadow_chain(test);
            }
            self.visit_block(&node.body);
        }
        if constant == Some(true) {
            self.finish_loop(false);
            return;
        }
        let scope = self.local_builder_scopes.last_mut().expect("while");
        let mut exits = scope.exits.take().expect("while exits");
        exits.back_edges.extend(self.take_arm());
        if !diverged {
            // A failed test still executes all of its assignments. Only
            // fallthrough and continue retest; a break exits immediately.
            if (!first.is_empty() || start != end) && !self.retesting {
                if let Some(prior) = self.join_paths(exits.back_edges) {
                    self.push_block_scopes();
                    self.local_builder_scopes.last_mut().expect("retest").exits = Some(LoopExits {
                        depth: Some(self.loop_depth),
                        label: exits.label.clone(),
                        paths: Vec::new(),
                        back_edges: Vec::new(),
                    });
                    self.apply_writes(prior);
                    // Reuse the AST for one bounded transfer, preserving
                    // any newly reachable operation on the next test.
                    let offset = self.operations.len();
                    self.retesting = true;
                    self.visit_expr(test);
                    self.retesting = false;
                    let extra = self.operations.split_off(offset);
                    for fact in extra {
                        if !self.operations[start..end].contains(&fact) {
                            self.operations.push(fact);
                        }
                    }
                    let repeated = self
                        .local_builder_scopes
                        .last_mut()
                        .expect("retest")
                        .exits
                        .take()
                        .expect("retest exits");
                    exits.paths.extend(repeated.paths);
                    exits.paths.extend(self.take_arm());
                }
            } else {
                exits.paths.extend(exits.back_edges);
            }
            exits.paths.push(first);
        }
        if let Some(joined) = self.join_paths(exits.paths) {
            self.apply_writes(joined);
        } else {
            self.stop_path();
        }
    }

    pub(in crate::rust) fn finish_loop(&mut self, conditional: bool) {
        let scope = self.local_builder_scopes.last_mut().expect("loop");
        let mut exits = scope.exits.take().expect("loop exits");
        let fallthrough = self.take_arm();
        if conditional {
            exits.paths.push(Bindings::default());
            exits.paths.extend(fallthrough);
            exits.paths.extend(exits.back_edges);
        } else if exits.depth.is_none() {
            exits.paths.extend(fallthrough);
        } else {
            // A later break inherits earlier iteration writes only where
            // the breaking path did not replace them.
            exits.back_edges.extend(fallthrough);
            if let Some(prior) = self.join_paths(exits.back_edges) {
                let mut carried = Vec::new();
                for path in &exits.paths {
                    let mut writes = prior.clone();
                    writes.extend(path.clone());
                    carried.push(writes);
                }
                exits.paths.extend(carried);
            }
        }
        if let Some(joined) = self.join_paths(exits.paths) {
            self.apply_writes(joined);
        } else {
            self.stop_path();
        }
    }

    fn join_paths(&mut self, paths: Vec<Bindings>) -> Option<Bindings> {
        let mut paths = paths.into_iter();
        let mut joined = paths.next()?;
        for path in paths {
            self.push_block_scopes();
            self.join_builder_branches(joined, path);
            joined = self.take_branch();
        }
        Some(joined)
    }
}
