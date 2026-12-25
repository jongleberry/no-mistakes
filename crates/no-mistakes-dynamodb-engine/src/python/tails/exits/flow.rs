use super::collect::{root_name, transfers};
use crate::carriers::{Carriers, Carry};
use crate::python::retry::name;
use ruff_python_ast::{helpers::any_over_expr, ExceptHandler, Expr, Stmt};
use ruff_text_size::Ranged;

// What `seed` still holds when `body` reaches the offset `until`.
pub(super) fn flow(body: &[Stmt], until: u32, seed: &str) -> Carry {
    let mut flow = Flow {
        until,
        carriers: Carriers::new(seed),
    };
    flow.block(body, true);
    flow.carriers.of(seed)
}

struct Flow {
    until: u32,
    carriers: Carriers,
}

impl Flow {
    fn value(&self, expr: &Expr) -> Carry {
        let yes = |e: &Expr| name(e).is_some_and(|id| self.carriers.of(id) == Carry::Yes);
        // A count or a comparison is computed from the items without holding them.
        let counts = matches!(expr, Expr::Compare(_) | Expr::UnaryOp(_))
            || matches!(expr, Expr::Call(c) if name(&c.func) == Some("len"));
        if transfers(expr, &yes) {
            Carry::Yes
        } else if !counts
            && any_over_expr(expr, |e| {
                name(e).is_some_and(|id| self.carriers.of(id) != Carry::No)
            })
        {
            Carry::Maybe
        } else {
            Carry::No
        }
    }

    fn block(&mut self, body: &[Stmt], sure: bool) {
        for stmt in body {
            if stmt.start().to_u32() < self.until {
                self.step(stmt, sure);
            }
        }
    }

    fn step(&mut self, stmt: &Stmt, sure: bool) {
        let finished = stmt.end().to_u32() < self.until;
        match stmt {
            Stmt::Assign(a) if finished => {
                for target in &a.targets {
                    self.write(target, &a.value, sure);
                }
            }
            Stmt::AnnAssign(a) if finished => {
                if let Some(value) = &a.value {
                    self.write(&a.target, value, sure);
                }
            }
            Stmt::AugAssign(a) if finished => {
                let value = self.value(&a.value);
                if let Some(root) = root_name(&a.target) {
                    self.carriers.add(root, value);
                }
            }
            Stmt::Expr(e) if finished => self.mutate(&e.value),
            Stmt::For(f) => {
                let value = self.value(&f.iter);
                let mut vars = Vec::new();
                super::super::collect_target(&f.target, &mut vars);
                vars.iter().for_each(|v| self.carriers.add(v, value));
                self.block(&f.body, false);
            }
            Stmt::While(w) => self.block(&w.body, false),
            Stmt::If(i) => {
                self.block(&i.body, false);
                for clause in &i.elif_else_clauses {
                    self.block(&clause.body, false);
                }
            }
            Stmt::Match(m) => m.cases.iter().for_each(|c| self.block(&c.body, false)),
            Stmt::Try(t) => {
                // Around the retry, the statements before it in the try all ran.
                self.block(&t.body, sure && !finished);
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    self.block(&h.body, false);
                }
                self.block(&t.finalbody, sure);
            }
            Stmt::With(w) => self.block(&w.body, sure),
            _ => {}
        }
    }

    fn write(&mut self, target: &Expr, value: &Expr, sure: bool) {
        match target {
            Expr::Name(n) => {
                let itself = any_over_expr(value, |e| name(e) == Some(n.id.as_str()));
                let value = self.value(value);
                self.carriers.assign(&n.id, value, itself, sure);
            }
            Expr::Tuple(t) => t.elts.iter().for_each(|t| self.write(t, value, sure)),
            _ => {
                let value = self.value(value);
                if let Some(root) = root_name(target) {
                    self.carriers.add(root, value);
                }
            }
        }
    }

    // `merged.update(pending)` and friends put their argument into the receiver.
    fn mutate(&mut self, expr: &Expr) {
        let Some(c) = expr.as_call_expr() else {
            return;
        };
        let Some(attr) = c.func.as_attribute_expr() else {
            return;
        };
        if matches!(attr.attr.as_str(), "append" | "extend" | "update" | "add") {
            let value = c.arguments.args.iter().map(|a| self.value(a)).max();
            if let (Some(root), Some(value)) = (root_name(&attr.value), value) {
                self.carriers.add(root, value);
            }
        }
    }
}
