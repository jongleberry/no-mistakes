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
                    if let Some(module) = self.import_module(import) {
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
pub(super) fn excluded(body: &[Stmt]) -> Option<bool> {
    body.iter().rev().find_map(|stmt| {
        let value = match stmt {
            Stmt::Assign(a) if a.targets.iter().any(test_flag) => a.value.as_ref(),
            Stmt::AnnAssign(a) if test_flag(&a.target) => a.value.as_deref()?,
            _ => return None,
        };
        Some(matches!(value, Expr::BooleanLiteral(literal) if !literal.value))
    })
}

fn test_flag(expr: &Expr) -> bool {
    expr.as_name_expr()
        .is_some_and(|name| name.id == "__test__")
}

impl Reader<'_> {
    // A test runs after the module loads. Only keep imports that agree on
    // all paths reaching the test. A handler that reraises cannot reach it.
    pub(super) fn bind_global(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Try(t) => {
                self.bind_try(t);
                self.bind_all(&t.finalbody);
            }
            Stmt::With(w) => self.bind_all(&w.body),
            Stmt::If(branch) => {
                let mut branches = self
                    .arms(branch)
                    .into_iter()
                    .filter(|arm| arm.condition != Some(false));
                let entry = self.imports.clone();
                if let Some(first) = branches.next() {
                    self.bind_all(first.body);
                }
                for arm in branches {
                    self.join(&entry, arm.body);
                }
            }
            _ => self.bind(stmt),
        }
    }

    pub(super) fn bind_try(&mut self, t: &ruff_python_ast::StmtTry) {
        let entry = self.imports.clone();
        self.bind_all(&t.body);
        self.bind_all(&t.orelse);
        for ruff_python_ast::ExceptHandler::ExceptHandler(handler) in &t.handlers {
            self.join(&entry, &handler.body);
        }
    }

    fn join(&mut self, entry: &super::lineage::Bindings, branch: &[Stmt]) {
        if matches!(branch.last(), Some(Stmt::Raise(_))) {
            return;
        }
        let mut agreed = std::mem::replace(&mut self.imports, entry.clone());
        self.bind_all(branch);
        super::marks::merge(&mut agreed, &self.imports);
        self.imports = agreed;
    }

    fn bind_all(&mut self, body: &[Stmt]) {
        for stmt in body {
            self.bind_global(stmt);
        }
    }
}

impl Reader<'_> {
    fn import_module(&self, import: &ruff_python_ast::StmtImportFrom) -> Option<String> {
        let module = import.module.as_ref().map(|m| m.as_str());
        if import.level == 0 {
            return module.map(str::to_owned);
        }
        let mut package = self.package;
        for _ in 1..import.level {
            package = package.rsplit_once('.')?.0;
        }
        if package.is_empty() {
            return None;
        }
        Some(match module {
            Some(name) => format!("{package}.{name}"),
            None => package.to_owned(),
        })
    }
}
