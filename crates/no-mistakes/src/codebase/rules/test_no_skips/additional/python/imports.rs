use super::{Expr, Reader, Stmt};

impl Reader<'_> {
    pub(super) fn unbind(&mut self, target: &Expr) {
        match target {
            Expr::Name(n) => {
                self.imports.remove(n.id.as_str());
            }
            Expr::Tuple(t) => t.elts.iter().for_each(|e| self.unbind(e)),
            Expr::List(l) => l.elts.iter().for_each(|e| self.unbind(e)),
            Expr::Starred(s) => self.unbind(&s.value),
            _ => {}
        }
    }

    pub(super) fn bind(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Import(import) => {
                for a in &import.names {
                    let (local, path) = if let Some(alias) = &a.asname {
                        (alias.as_str(), a.name.as_str())
                    } else {
                        let root = a.name.split('.').next().unwrap_or_default();
                        (root, root)
                    };
                    self.imports.insert(local.to_owned(), path.to_owned());
                }
            }
            Stmt::ImportFrom(import) => {
                for a in &import.names {
                    let local = a.asname.as_ref().unwrap_or(&a.name).as_str();
                    self.imports.remove(local);
                    if let Some(module) = import.module.as_ref().filter(|_| import.level == 0) {
                        self.imports
                            .insert(local.to_owned(), format!("{module}.{}", a.name));
                    }
                }
            }
            Stmt::Assign(a) => {
                let mark = self.alias(&a.value);
                for target in &a.targets {
                    self.assign(target, mark.as_deref());
                }
            }
            Stmt::AnnAssign(a) if a.value.is_some() => {
                let mark = a.value.as_deref().and_then(|value| self.alias(value));
                self.assign(&a.target, mark.as_deref());
            }
            Stmt::AugAssign(a) => self.unbind(&a.target),
            Stmt::For(f) => self.unbind(&f.target),
            Stmt::FunctionDef(f) => {
                self.imports.remove(f.name.as_str());
            }
            Stmt::ClassDef(c) => {
                self.imports.remove(c.name.as_str());
            }
            _ => {}
        }
    }
}

/// The last direct assignment determines pytest's collection flag.
pub(super) fn excluded(body: &[Stmt]) -> bool {
    body.iter()
        .rev()
        .find_map(|stmt| {
            let value = match stmt {
                Stmt::Assign(a) if a.targets.iter().any(test_flag) => a.value.as_ref(),
                Stmt::AnnAssign(a) if test_flag(&a.target) => a.value.as_deref()?,
                _ => return None,
            };
            Some(matches!(value, Expr::BooleanLiteral(literal) if !literal.value))
        })
        .unwrap_or(false)
}

fn test_flag(expr: &Expr) -> bool {
    expr.as_name_expr()
        .is_some_and(|name| name.id == "__test__")
}

impl Reader<'_> {
    // A test runs after the module loads. Only keep imports that agree on
    // all paths reaching the test. A handler that reraises cannot reach it.
    pub(super) fn bind_global(&mut self, stmt: &Stmt) {
        let entry;
        let mut branches = Vec::new();
        let mut finally: &[Stmt] = &[];
        match stmt {
            Stmt::Try(t) => {
                entry = self.imports.clone();
                for ruff_python_ast::ExceptHandler::ExceptHandler(handler) in &t.handlers {
                    branches.push(handler.body.as_slice());
                }
                self.bind_all(&t.body);
                self.bind_all(&t.orelse);
                finally = &t.finalbody;
            }
            Stmt::If(branch) => {
                entry = self.imports.clone();
                let clauses = &branch.elif_else_clauses;
                branches.extend(clauses.iter().map(|clause| clause.body.as_slice()));
                if clauses.last().is_none_or(|clause| clause.test.is_some()) {
                    branches.push(&[]);
                }
                self.bind_all(&branch.body);
            }
            _ => return self.bind(stmt),
        }
        for branch in branches {
            if matches!(branch.last(), Some(Stmt::Raise(_))) {
                continue;
            }
            let mut agreed = std::mem::replace(&mut self.imports, entry.clone());
            self.bind_all(branch);
            super::marks::merge(&mut agreed, &self.imports);
            self.imports = agreed;
        }
        self.bind_all(finally);
    }

    fn bind_all(&mut self, body: &[Stmt]) {
        for stmt in body {
            self.bind_global(stmt);
        }
    }
}

pub(super) fn last_mark(body: &[Stmt]) -> Option<(&Stmt, &Expr)> {
    let mark = |e: &Expr| e.as_name_expr().is_some_and(|n| n.id == "pytestmark");
    body.iter().rev().find_map(|s| match s {
        Stmt::Assign(a) if a.targets.iter().any(mark) => Some((s, a.value.as_ref())),
        Stmt::AnnAssign(a) if mark(&a.target) => Some((s, a.value.as_deref()?)),
        _ => None,
    })
}

impl Reader<'_> {
    pub(super) fn base(&self, bases: &[Expr]) -> Option<&'static str> {
        let mut result = Some("<local>");
        for base in bases {
            match self.name(base).as_str() {
                "unittest.IsolatedAsyncioTestCase" if !base.is_call_expr() => {
                    return Some("unittest.IsolatedAsyncioTestCase");
                }
                "unittest.TestCase" if !base.is_call_expr() => result = Some("unittest.TestCase"),
                "<local>" => {}
                "" if base.as_name_expr().is_some_and(|n| n.id == "object") => {}
                _ if result != Some("unittest.TestCase") => result = None,
                _ => {}
            }
        }
        result
    }
}
