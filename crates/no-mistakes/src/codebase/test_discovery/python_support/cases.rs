use ruff_python_ast::{Expr, Stmt, StmtClassDef};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Cases {
    modules: BTreeSet<String>,
    cases: BTreeSet<String>,
    project: BTreeSet<String>,
    helpers: BTreeSet<String>,
}

impl Cases {
    pub(super) fn import(&mut self, stmt: &Stmt, local: &dyn Fn(&str) -> bool) {
        let (module, aliases, relative) = match stmt {
            Stmt::Import(import) => ("", &import.names, false),
            Stmt::ImportFrom(import) => (
                import.module.as_ref().map_or("", |id| id.as_str()),
                &import.names,
                import.level > 0,
            ),
            _ => return,
        };
        for alias in aliases {
            let name = alias.name.as_str();
            let bound = alias.asname.as_ref().map_or(name, |id| id.as_str());
            let root = if module.is_empty() { name } else { module };
            if relative || local(root.split('.').next().unwrap_or_default()) {
                self.project.insert(bound.to_owned());
            } else if module.is_empty() && name == "unittest" {
                self.modules.insert(bound.to_owned());
            } else if matches!(module, "unittest" | "unittest.case") && name == "TestCase" {
                self.cases.insert(bound.to_owned());
            }
        }
    }

    pub(super) fn only_helpers(&self, body: &[Stmt]) -> bool {
        !self.helpers.is_empty()
            && body.iter().all(|stmt| match stmt {
                // A from-import can expose a runnable TestCase under any name.
                Stmt::Import(_) => true,
                Stmt::ImportFrom(import) => {
                    import.level == 0
                        && import.module.as_ref().is_some_and(|module| {
                            matches!(module.as_str(), "unittest" | "unittest.case")
                        })
                        && import
                            .names
                            .iter()
                            .all(|alias| alias.name.as_str() == "TestCase")
                }
                Stmt::ClassDef(class) => self.helpers.contains(class.name.as_str()),
                Stmt::Expr(expr) => expr.value.is_string_literal_expr(),
                _ => false,
            })
    }

    fn standard(&self, base: &Expr) -> bool {
        match base {
            Expr::Name(name) => self.cases.contains(name.id.as_str()),
            Expr::Attribute(attr) if attr.attr.as_str() == "TestCase" => {
                matches!(&*attr.value, Expr::Name(name) if self.modules.contains(name.id.as_str()))
            }
            _ => false,
        }
    }

    // Only rule out inherited methods when every base is known. A mixin or
    // repository class may provide tests regardless of its spelling.
    pub(super) fn inherits(&mut self, class: &StmtClassDef) -> bool {
        let bases = class.bases();
        if bases.is_empty() {
            return false;
        }
        if bases.iter().all(|base| self.standard(base)) {
            self.helpers.insert(class.name.to_string());
            return !class.decorator_list.is_empty() || !class.keywords().is_empty();
        }
        class.name.starts_with("Test") || bases.iter().any(|base| self.may_supply(base))
    }

    fn may_supply(&self, base: &Expr) -> bool {
        match base {
            Expr::Name(name) => {
                self.standard(base)
                    || name.id.contains("Test")
                    || self.project.contains(name.id.as_str())
            }
            Expr::Attribute(attr) => {
                attr.attr.contains("Test")
                    || matches!(&*attr.value, Expr::Name(name) if self.project.contains(name.id.as_str()))
            }
            Expr::Subscript(sub) => self.may_supply(&sub.value),
            _ => true,
        }
    }
}
