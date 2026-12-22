use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct ImportScan {
    pub(super) os_names: BTreeSet<String>,
    pub(super) environ_names: BTreeSet<String>,
    pub(super) getenv_names: BTreeSet<String>,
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
                    let local = alias.asname.as_ref().unwrap_or(&alias.name).id.to_string();
                    if alias.name.id.as_str() == "os" {
                        self.os_names.insert(local);
                    } else if self.recognizes(&local) {
                        self.shadowed = true;
                    }
                }
            }
            Stmt::ImportFrom(import) => {
                let from_os = import
                    .module
                    .as_ref()
                    .is_some_and(|module| module.id.as_str() == "os");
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
                            _ => {}
                        }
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
