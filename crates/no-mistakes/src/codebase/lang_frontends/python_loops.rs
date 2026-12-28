// A provider written inside a loop is only definite if the loop runs and
// every exit agrees. Keep imports from possible paths for test traversal.
fn populated(items: &[Expr]) -> Option<bool> {
    if items.is_empty() {
        Some(false)
    } else {
        items
            .iter()
            .any(|item| !matches!(item, Expr::Starred(_)))
            .then_some(true)
    }
}

impl<'a> Reader<'a> {
    fn for_loop(&mut self, block: &'a ruff_python_ast::StmtFor) {
        self.visit_expr(&block.iter);
        let runs = populated_iterable(&block.iter);
        self.loop_paths(
            runs,
            may_repeat(&block.iter),
            Some(&block.target),
            &block.body,
            &block.orelse,
        );
    }

    fn while_loop(&mut self, block: &'a ruff_python_ast::StmtWhile) {
        self.visit_expr(&block.test);
        let runs = match &*block.test {
            Expr::BooleanLiteral(test) => Some(test.value),
            _ => None,
        };
        self.loop_paths(runs, true, None, &block.body, &block.orelse);
    }

    fn loop_paths(
        &mut self,
        runs: Option<bool>,
        repeats: bool,
        target: Option<&'a Expr>,
        body: &'a [Stmt],
        otherwise: &'a [Stmt],
    ) {
        if runs == Some(false) {
            self.visit_body(otherwise);
            return;
        }
        let initial = runs.is_none().then(|| Branch::save(self));
        if let Some(target) = target {
            if self.writes_exports() {
                self.file.exports.loop_target(target);
            }
            self.visit_expr(target);
        }
        self.exits.push(Exits::at(self));
        self.visit_body(body);
        let exits = self.exits.pop().expect("loop scope");
        let mut normal = Branch::save(self);
        let falls_through = !body.iter().any(terminates);
        let normal_exit =
            runs.is_none() || (target.is_some() && (falls_through || !exits.continues.is_empty()));
        if repeats {
            for state in exits
                .continues
                .iter()
                .chain(falls_through.then_some(&normal))
            {
                exits.repeat_calls(self, state);
                exits.repeat_reads(
                    &mut self.file,
                    &state.modules,
                    &state.global_writes,
                    &state.uncertain_globals,
                );
            }
        }
        for state in exits.continues.into_iter().chain(initial) {
            normal.merge(state, self);
        }
        normal.restore(self);
        if normal_exit {
            self.visit_body(otherwise);
        }
        if !exits.breaks.is_empty() {
            let mut joined = Branch::save(self);
            for exit in exits.breaks {
                joined.merge(exit, self);
            }
            joined.restore(self);
        }
    }

    fn statements(&mut self, body: &'a [Stmt]) {
        for stmt in body {
            self.visit_stmt(stmt);
            match stmt {
                Stmt::Break(_) | Stmt::Continue(_) => {
                    let state = Branch::save(self);
                    if let Some(exits) = self.exits.last_mut() {
                        if matches!(stmt, Stmt::Break(_)) {
                            exits.breaks.push(state);
                        } else {
                            exits.continues.push(state);
                        }
                    }
                    break;
                }
                _ if terminates(stmt) => break,
                _ => {}
            }
        }
    }
}

impl Reader<'_> {
    // PEP 572 binds the target outside every containing comprehension.
    // A filter or lazy iterator can skip the assignment.
    fn walrus(&mut self, name: &str) {
        let Some(index) = self.scopes.iter().rposition(|s| !s.comprehension) else {
            return;
        };
        let imported = self.lookup_binding(name).0.is_some();
        self.scopes[index].factories.remove(name);
        self.scopes[index].modules.insert(name.to_owned(), None);
        if index == 0 {
            self.file.declared.remove(name);
            self.file.bindings.remove(name);
            self.file
                .bound
                .insert(name.to_owned(), self.file.stars.len());
        }
        if imported {
            self.file.uncertain.insert(name.to_owned());
        }
    }
}

// An exhaustive conditional stops the enclosing block only when every
// reachable arm stops. The visitor has already recorded individual exits.
pub(in super::super) fn terminates(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(_) | Stmt::Raise(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
        Stmt::If(branch) => {
            let first = (Some(&*branch.test), &branch.body);
            let rest = branch
                .elif_else_clauses
                .iter()
                .map(|arm| (arm.test.as_ref(), &arm.body));
            for (test, body) in std::iter::once(first).chain(rest) {
                if matches!(test, Some(Expr::BooleanLiteral(flag)) if !flag.value) {
                    continue;
                }
                if !body.iter().any(terminates) {
                    return false;
                }
                if test.is_none() || matches!(test, Some(Expr::BooleanLiteral(_))) {
                    return true;
                }
            }
            false
        }
        Stmt::Try(block) => {
            block.finalbody.iter().any(terminates)
                || (block.handlers.is_empty() && block.body.iter().any(terminates))
        }
        _ => false,
    }
}

pub(in super::super) fn may_repeat(iter: &Expr) -> bool {
    let items = match iter {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        Expr::Set(set) => &set.elts,
        Expr::Dict(dict) => {
            let unpack = dict.items.first().is_some_and(|item| item.key.is_none());
            return dict.items.len() > 1 || unpack;
        }
        Expr::StringLiteral(text) => return text.value.to_str().chars().nth(1).is_some(),
        _ => return true,
    };
    items.len() > 1 || matches!(items.first(), Some(Expr::Starred(_)))
}

pub(in super::super) fn populated_iterable(iter: &Expr) -> Option<bool> {
    match iter {
        Expr::Tuple(tuple) => populated(&tuple.elts),
        Expr::List(list) => populated(&list.elts),
        Expr::Set(set) => populated(&set.elts),
        Expr::Dict(dict) if dict.items.is_empty() => Some(false),
        Expr::Dict(dict) => dict
            .items
            .iter()
            .any(|item| item.key.is_some())
            .then_some(true),
        Expr::StringLiteral(text) => Some(!text.value.to_str().is_empty()),
        _ => None,
    }
}
