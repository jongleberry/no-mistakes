use super::mixins::Scope;
use ruff_python_ast::{Expr, Stmt, StmtClassDef};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Cases {
    pub(super) scope: Scope,
    pub(super) conditional: bool,
    uncertain: BTreeSet<String>,
    modules: BTreeSet<String>,
    cases: BTreeSet<String>,
    project: std::collections::BTreeMap<String, (u32, String)>,
    helpers: BTreeSet<String>,
    used_local: bool,
}

impl Cases {
    pub(super) fn needs_safeguard(&self, named: bool, body: &[Stmt]) -> bool {
        (self.used_local && !plain_chain(body))
            || ((named || self.used_local) && !self.only_helpers(body))
    }

    pub(super) fn shadow(&mut self, name: &str) {
        if self.conditional {
            self.uncertain.insert(name.to_owned());
        } else {
            self.uncertain.remove(name);
        }
        self.modules.remove(name);
        self.cases.remove(name);
        self.project.remove(name);
    }

    pub(super) fn import(&mut self, stmt: &Stmt, local: &dyn Fn(&str) -> bool) {
        self.rebindings(stmt);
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
            let plain = matches!(stmt, Stmt::Import(_)) && alias.asname.is_none();
            let name = if plain {
                name.split('.').next().unwrap_or(name)
            } else {
                name
            };
            let bound = alias.asname.as_ref().map_or(name, |id| id.as_str());
            self.shadow(bound);
            if self.conditional {
                continue;
            }
            let root = if module.is_empty() { name } else { module };
            if relative || local(root.split('.').next().unwrap_or_default()) {
                let level = match stmt {
                    Stmt::ImportFrom(import) => import.level,
                    _ => 0,
                };
                let qualified = if module.is_empty() {
                    name.to_owned()
                } else {
                    format!("{module}.{name}")
                };
                self.project.insert(bound.to_owned(), (level, qualified));
            } else if module.is_empty() && name == "unittest" {
                self.modules.insert(bound.to_owned());
            } else if matches!(module, "unittest" | "unittest.case") && name == "TestCase" {
                self.cases.insert(bound.to_owned());
            }
        }
    }

    fn only_helpers(&self, body: &[Stmt]) -> bool {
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

    pub(super) fn standard(&self, base: &Expr) -> bool {
        match base {
            Expr::Name(name) => self.cases.contains(name.id.as_str()),
            Expr::Attribute(attr) if attr.attr.as_str() == "TestCase" => {
                matches!(&*attr.value, Expr::Name(name) if self.modules.contains(name.id.as_str()))
            }
            _ => false,
        }
    }

    // Follow project bases regardless of spelling. Keep unresolved project
    // imports and the existing Test-name heuristic for external classes.
    pub(super) fn inherits(
        &mut self,
        class: &StmtClassDef,
        named: bool,
        may_supply: &dyn Fn(u32, &str) -> bool,
    ) -> bool {
        let bases = class.bases();
        if bases.is_empty() {
            return false;
        }
        let mut local = false;
        if bases.iter().all(|base| {
            if self.standard(base) {
                return true;
            }
            // Only prove a local chain empty when a filename or class name
            // would otherwise keep it. Other modules retain the usual base checks.
            if !named && !class.name.starts_with("Test") {
                return false;
            }
            local = true;
            matches!(base, Expr::Name(name) if self.helpers.contains(name.id.as_str()))
        }) {
            self.used_local |= local;
            // Class statements run at definition time. An arbitrary call can
            // populate locals() with runnable methods under computed names.
            if !class.decorator_list.is_empty()
                || !class.keywords().is_empty()
                || !class.body.iter().all(helper_statement)
            {
                return true;
            }
            self.helpers.insert(class.name.to_string());
            return false;
        }
        let mut project = false;
        let mut unresolved = false;
        for base in bases {
            if self.standard(base) {
                continue;
            }
            if let Some((level, name)) = self.project_base(base) {
                project = true;
                if may_supply(level, &name) {
                    return true;
                }
            } else {
                unresolved = true;
                if self.unknown_base(base) {
                    return true;
                }
            }
        }
        if project {
            return unresolved
                || !class.decorator_list.is_empty()
                || !class.keywords().is_empty()
                || !class.body.iter().all(helper_statement);
        }
        class.name.starts_with("Test") || bases.iter().any(|base| self.standard(base))
    }

    pub(super) fn project_base(&self, base: &Expr) -> Option<(u32, String)> {
        match base {
            Expr::Name(name) => self.project.get(name.id.as_str()).cloned(),
            Expr::Attribute(attr) => {
                let (level, owner) = self.project_base(&attr.value)?;
                Some((level, format!("{owner}.{}", attr.attr)))
            }
            Expr::Subscript(sub) => self.project_base(&sub.value),
            _ => None,
        }
    }
}

include!("rebindings.rs");

pub(super) fn helper_statement(stmt: &Stmt) -> bool {
    match stmt {
        // Test names on functions and assignments are checked by TestEvidence.
        Stmt::Pass(_) | Stmt::FunctionDef(_) => true,
        Stmt::Expr(expr) => expr.value.is_literal_expr(),
        Stmt::Assign(assign) => assign.value.is_literal_expr(),
        Stmt::AnnAssign(assign) => assign.value.as_deref().is_none_or(Expr::is_literal_expr),
        _ => false,
    }
}
