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

#[derive(Default)]
struct Writes<'a>(Vec<&'a Stmt>);

impl<'a> Visitor<'a> for Writes<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ClassDef(_) | Stmt::FunctionDef(_) => {}
            Stmt::If(branch) if branch.test.is_boolean_literal_expr() => {
                if matches!(branch.test.as_ref(),Expr::BooleanLiteral(b) if b.value) {
                    self.visit_body(&branch.body);
                } else {
                    for clause in &branch.elif_else_clauses {
                        self.visit_body(&clause.body);
                    }
                }
            }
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
        for stmt in body {
            if let Some(expr) = assignment(stmt).filter(|_| !matches!(stmt, Stmt::AugAssign(_))) {
                direct = Some((expr, self.imports.clone()));
                guarded = None;
                params = self.may_parametrize(expr);
            } else {
                let mut writes = Writes::default();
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
