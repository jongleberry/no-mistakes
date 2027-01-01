use super::{Expr, Reader, Stmt, Visitor};
use ruff_python_ast::visitor::walk_stmt;

fn assignment(stmt: &Stmt) -> Option<&Expr> {
    let mark = |e: &Expr| e.as_name_expr().is_some_and(|n| n.id == "pytestmark");
    match stmt {
        Stmt::Assign(a) if a.targets.iter().any(mark) => Some(&a.value),
        Stmt::AnnAssign(a) if mark(&a.target) => a.value.as_deref(),
        Stmt::AugAssign(a) if mark(&a.target) => Some(&a.value),
        _ => None,
    }
}

struct Writes<'a, 'r, 's>(Vec<&'a Stmt>, &'r Reader<'s>);

impl<'a> Visitor<'a> for Writes<'a, '_, '_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ClassDef(_) | Stmt::FunctionDef(_) => {}
            Stmt::If(branch) => {
                for arm in self.1.arms(branch) {
                    self.visit_body(arm.body);
                }
            }
            Stmt::While(w) if self.1.truth(&w.test) == Some(false) => self.visit_body(&w.orelse),
            _ if assignment(stmt).is_some() => self.0.push(stmt),
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, _: &'a Expr) {}
}

impl Reader<'_> {
    fn may_parametrize(&self, value: &Expr) -> bool {
        if let Expr::List(list) = value {
            return list.elts.iter().any(|item| self.may_parametrize(item));
        }
        let name = self.name(value);
        name == "pytest.mark.parametrize" || !name.starts_with("pytest.mark.")
    }

    // Resolve the last write with the bindings in effect at that point.
    // A later definite assignment supersedes any earlier guarded write.
    pub(super) fn suite_marks(&mut self, body: &[Stmt]) -> bool {
        let mut direct = None;
        let mut guarded = None;
        let mut params = false;
        let mut pending: Vec<_> = body.iter().rev().collect();
        while let Some(stmt) = pending.pop() {
            if let Stmt::If(branch) = stmt {
                if let Some(arm) = self.arms(branch).last().filter(|arm| !arm.guarded) {
                    pending.extend(arm.body.iter().rev());
                    continue;
                }
            }
            if let Some(expr) = assignment(stmt).filter(|_| !matches!(stmt, Stmt::AugAssign(_))) {
                direct = Some((expr, self.imports.clone()));
                guarded = None;
                params = self.may_parametrize(expr);
            } else {
                let mut writes = Writes(Vec::new(), self);
                writes.visit_stmt(stmt);
                for write in writes.0 {
                    guarded = Some(write);
                    if let Some(value) = assignment(write) {
                        params |= self.may_parametrize(value);
                    }
                }
            }
            self.bind_global(stmt);
        }
        if let Some(write) = guarded {
            let message = "Cannot determine the final pytestmark after a conditional write. Check the branches or assign the final mark directly.";
            self.cases.skip_gaps.insert(self.line(write), message);
        } else if let Some((expr, bindings)) = direct {
            let saved = std::mem::replace(&mut self.imports, bindings);
            params = self.mark(expr, true);
            self.imports = saved;
        }
        params
    }
}
