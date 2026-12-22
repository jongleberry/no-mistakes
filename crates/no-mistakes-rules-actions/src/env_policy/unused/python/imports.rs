use super::spawn;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt, StmtFunctionDef, StmtImport, StmtImportFrom, StmtWith};
use std::collections::BTreeSet;

fn first_part(dotted: &str) -> &str {
    dotted.split('.').next().unwrap_or(dotted)
}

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

    fn import(&mut self, import: &StmtImport) {
        for alias in &import.names {
            let module = alias.name.id.as_str();
            self.module_roots.insert(first_part(module).to_string());
            let local = alias.asname.as_ref().unwrap_or(&alias.name).id.to_string();
            match module {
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
            if module != "os" && self.recognizes(&local) {
                self.shadowed = true;
            }
        }
    }

    fn import_from(&mut self, import: &StmtImportFrom) {
        let module = import.module.as_ref().map(|module| module.id.as_str());
        if import.level > 0 {
            self.relative_roots
                .insert(module.unwrap_or_default().to_string());
        } else if let Some(module) = module {
            self.module_roots.insert(first_part(module).to_string());
        }
        for alias in &import.names {
            let local = alias.asname.as_ref().unwrap_or(&alias.name).id.to_string();
            match module {
                Some("os") => match alias.name.id.as_str() {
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
                },
                Some("asyncio")
                    if matches!(
                        alias.name.id.as_str(),
                        "create_subprocess_exec" | "create_subprocess_shell"
                    ) =>
                {
                    self.spawn_names.insert(local);
                }
                Some("pty") if alias.name.id.as_str() == "spawn" => {
                    self.spawn_names.insert(local);
                }
                _ if self.recognizes(&local) => self.shadowed = true,
                _ => {}
            }
        }
    }

    fn with_items(&mut self, statement: &StmtWith) {
        for item in &statement.items {
            if let Some(target) = &item.optional_vars {
                self.target(target);
            }
        }
    }

    fn function_def(&mut self, function: &StmtFunctionDef) {
        if self.recognizes(function.name.as_str()) {
            self.shadowed = true;
        }
        for parameter in &function.parameters {
            if self.recognizes(parameter.name().as_str()) {
                self.shadowed = true;
            }
        }
    }
}

impl<'a> Visitor<'a> for ImportScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Import(import) => self.import(import),
            Stmt::ImportFrom(import) => self.import_from(import),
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
            Stmt::With(statement) => self.with_items(statement),
            Stmt::FunctionDef(function) => self.function_def(function),
            Stmt::ClassDef(class) if self.recognizes(class.name.as_str()) => {
                self.shadowed = true;
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}
