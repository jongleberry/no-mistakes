use super::spawn;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct ImportScan {
    pub(super) os_names: BTreeSet<String>,
    pub(super) environ_names: BTreeSet<String>,
    pub(super) getenv_names: BTreeSet<String>,
    pub(super) spawn_names: BTreeSet<String>,
    pub(super) asyncio_names: BTreeSet<String>,
    pub(super) pty_names: BTreeSet<String>,
    pub(super) module_roots: BTreeSet<String>,
    pub(super) relative_roots: BTreeSet<String>,
    shadowed: bool,
}

impl ImportScan {
    pub(super) fn shadowed(&self) -> bool {
        self.shadowed
    }

    fn recognizes(&self, name: &str) -> bool {
        self.os_names.contains(name)
            || self.environ_names.contains(name)
            || self.getenv_names.contains(name)
            || matches!(name, "os" | "environ" | "getenv")
    }

    fn target(&mut self, expr: &Expr) {
        match expr {
            Expr::Name(name) if self.recognizes(name.id.as_str()) => self.shadowed = true,
            Expr::Tuple(tuple) => {
                for element in &tuple.elts {
                    self.target(element);
                }
            }
            Expr::List(list) => {
                for element in &list.elts {
                    self.target(element);
                }
            }
            Expr::Starred(starred) => self.target(&starred.value),
            _ => {}
        }
    }
}

impl<'a> Visitor<'a> for ImportScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    let root = alias
                        .name
                        .id
                        .split('.')
                        .next()
                        .unwrap_or(alias.name.id.as_str())
                        .to_string();
                    self.module_roots.insert(root);
                    let local = alias.asname.as_ref().unwrap_or(&alias.name).id.to_string();
                    match alias.name.id.as_str() {
                        "os" => {
                            self.os_names.insert(local.clone());
                        }
                        "asyncio" => {
                            self.asyncio_names.insert(local.clone());
                        }
                        "pty" => {
                            self.pty_names.insert(local.clone());
                        }
                        _ => {}
                    }
                    if !matches!(alias.name.id.as_str(), "os") && self.recognizes(&local) {
                        self.shadowed = true;
                    }
                }
            }
            Stmt::ImportFrom(import) => {
                let from_os = import
                    .module
                    .as_ref()
                    .is_some_and(|module| module.id.as_str() == "os");
                let from_asyncio = import
                    .module
                    .as_ref()
                    .is_some_and(|module| module.id.as_str() == "asyncio");
                let from_pty = import
                    .module
                    .as_ref()
                    .is_some_and(|module| module.id.as_str() == "pty");
                if import.level > 0 {
                    let root = import
                        .module
                        .as_ref()
                        .map(|module| module.id.to_string())
                        .unwrap_or_default();
                    self.relative_roots.insert(root);
                } else if let Some(module) = &import.module {
                    let root = module
                        .id
                        .split('.')
                        .next()
                        .unwrap_or(module.id.as_str())
                        .to_string();
                    self.module_roots.insert(root);
                }
                for alias in &import.names {
                    let local = alias.asname.as_ref().unwrap_or(&alias.name).id.to_string();
                    if from_os {
                        match alias.name.id.as_str() {
                            "environ" => {
                                self.environ_names.insert(local);
                            }
                            "getenv" => {
                                self.getenv_names.insert(local);
                            }
                            attr if spawn::is_os_spawn_attr(attr) => {
                                self.spawn_names.insert(local);
                            }
                            _ => {}
                        }
                    } else if (from_asyncio
                        && matches!(
                            alias.name.id.as_str(),
                            "create_subprocess_exec" | "create_subprocess_shell"
                        ))
                        || (from_pty && alias.name.id.as_str() == "spawn")
                    {
                        self.spawn_names.insert(local);
                    } else if self.recognizes(&local) {
                        self.shadowed = true;
                    }
                }
            }
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.target(target);
                }
            }
            Stmt::AugAssign(assign) => self.target(&assign.target),
            Stmt::AnnAssign(assign) => self.target(&assign.target),
            Stmt::Delete(delete) => {
                for target in &delete.targets {
                    self.target(target);
                }
            }
            Stmt::For(statement) => self.target(&statement.target),
            Stmt::With(statement) => {
                for item in &statement.items {
                    if let Some(target) = &item.optional_vars {
                        self.target(target);
                    }
                }
            }
            Stmt::FunctionDef(function) => {
                if self.recognizes(function.name.as_str()) {
                    self.shadowed = true;
                }
                for parameter in &function.parameters {
                    if self.recognizes(parameter.name().as_str()) {
                        self.shadowed = true;
                    }
                }
            }
            Stmt::ClassDef(class) if self.recognizes(class.name.as_str()) => {
                self.shadowed = true;
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}
