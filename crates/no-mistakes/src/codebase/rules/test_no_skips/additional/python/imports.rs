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
            Stmt::Assign(a) => a.targets.iter().for_each(|e| self.unbind(e)),
            Stmt::AnnAssign(a) if a.value.is_some() => self.unbind(&a.target),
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
