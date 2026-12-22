use super::collect::root_name;
use super::transfers::transfers;
use crate::carriers::{Carriers, Carry};
use crate::python::retry::name;
use ruff_python_ast::{helpers::any_over_expr, Expr, Stmt};
use ruff_text_size::Ranged;

// What carries `seed` when `body` reaches the offset `until`.
pub(super) fn flow(body: &[Stmt], until: u32, seed: &str) -> Carriers {
    let mut flow = Flow {
        until,
        skip: None,
        carriers: Carriers::new(seed),
    };
    flow.block(body, true);
    flow.carriers
}

// Whether `value`, read at `until`, holds what `seed` held because of a write
// after the retry loop at `retry`.
pub(super) fn holds(body: &[Stmt], retry: u32, until: u32, seed: &str, value: &Expr) -> bool {
    let mut flow = Flow {
        until,
        skip: Some(retry),
        carriers: Carriers::new(seed),
    };
    flow.block(body, true);
    flow.value(value) != Carry::No
}

struct Flow {
    until: u32,
    // Writes up to and including the statement here are ignored.
    skip: Option<u32>,
    carriers: Carriers,
}

impl Flow {
    fn value(&self, expr: &Expr) -> Carry {
        let yes = |e: &Expr| name(e).is_some_and(|id| self.carriers.of(id) == Carry::Yes);
        if transfers(expr, &yes) {
            Carry::Yes
        } else if self.reads(expr) {
            Carry::Maybe
        } else {
            Carry::No
        }
    }

    // A count or a comparison is computed from the items without holding them.
    fn reads(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Name(n) => self.carriers.of(&n.id) != Carry::No,
            Expr::Compare(_) | Expr::UnaryOp(_) => false,
            Expr::Call(c)
                if matches!(
                    name(&c.func),
                    Some("len" | "bool" | "str" | "repr" | "any" | "all" | "isinstance")
                ) =>
            {
                false
            }
            _ => {
                any_over_expr(expr, |e| {
                    !std::ptr::eq(e, expr) && !matches!(e, Expr::Call(_)) && self.reads(e)
                }) || matches!(expr, Expr::Call(c)
                    if c.arguments.args.iter().any(|a| self.reads(a))
                        || c.arguments.keywords.iter().any(|k| self.reads(&k.value))
                        || self.reads(&c.func))
            }
        }
    }

    fn block(&mut self, body: &[Stmt], sure: bool) {
        for stmt in body {
            if stmt.start().to_u32() >= self.until {
                break;
            }
            self.step(stmt, sure);
        }
    }

    fn step(&mut self, stmt: &Stmt, sure: bool) {
        let start = stmt.start().to_u32();
        if self.skip == Some(start) {
            return;
        }
        let finished =
            stmt.end().to_u32() < self.until && self.skip.is_none_or(|skip| start > skip);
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
                self.block(&f.orelse, false);
            }
            Stmt::While(w) => {
                self.block(&w.body, false);
                self.block(&w.orelse, false);
            }
            Stmt::If(i) => {
                self.block(&i.body, false);
                for clause in &i.elif_else_clauses {
                    self.block(&clause.body, false);
                }
            }
            Stmt::Match(m) => m.cases.iter().for_each(|c| self.block(&c.body, false)),
            Stmt::Try(t) => {
                // A statement inside the try runs before a later one in it.
                let inside = !finished && sure;
                self.block(&t.body, inside);
                for ruff_python_ast::ExceptHandler::ExceptHandler(h) in &t.handlers {
                    self.block(&h.body, false);
                }
                self.block(&t.orelse, false);
                self.block(&t.finalbody, sure);
            }
            Stmt::With(w) => self.block(&w.body, sure),
            _ => {}
        }
    }

    fn write(&mut self, target: &Expr, value: &Expr, sure: bool) {
        match (target, value) {
            (Expr::Tuple(t), Expr::Tuple(v)) if t.elts.len() == v.elts.len() => {
                for (target, value) in t.elts.iter().zip(&v.elts) {
                    self.write(target, value, sure);
                }
            }
            (Expr::Tuple(t), _) => t.elts.iter().for_each(|t| self.write(t, value, sure)),
            (Expr::Name(n), _) => {
                let itself = any_over_expr(value, |e| name(e) == Some(n.id.as_str()));
                let value = self.value(value);
                self.carriers.assign(&n.id, value, itself, sure);
            }
            _ => {
                let value = self.value(value);
                if let Some(root) = root_name(target) {
                    self.carriers.add(root, value);
                }
            }
        }
    }

    fn mutate(&mut self, expr: &Expr) {
        let Some(c) = expr.as_call_expr() else {
            return;
        };
        let Some(attr) = c.func.as_attribute_expr() else {
            return;
        };
        if !matches!(
            attr.attr.as_str(),
            "append" | "extend" | "update" | "add" | "insert"
        ) {
            return;
        }
        let args = c.arguments.args.iter();
        let keywords = c.arguments.keywords.iter().map(|k| &k.value);
        let value = args.chain(keywords).map(|a| self.value(a)).max();
        if let (Some(root), Some(value)) = (root_name(&attr.value), value) {
            self.carriers.add(root, value);
        }
    }
}
