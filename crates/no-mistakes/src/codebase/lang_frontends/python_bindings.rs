//! Keep local imports and shadowing inside the scope that binds them.
use super::super::imports::{prefix_package, resolve_relative};
use super::Names;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ModModule, Stmt, StmtImportFrom};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
struct Scope {
    // None hides an outer import.
    modules: BTreeMap<String, Option<String>>,
    class: bool,
}

struct Reader<'a> {
    file: Names,
    scopes: Vec<Scope>,
    path: &'a Path,
    package: Option<&'a str>,
    root: Option<&'a Path>,
}

impl Names {
    pub(in super::super) fn read(
        tree: &ModModule,
        path: &Path,
        package: Option<&str>,
        root: Option<&Path>,
    ) -> Self {
        let mut reader = Reader {
            file: Self::default(),
            scopes: vec![Scope::default()],
            path,
            package,
            root,
        };
        reader.visit_body(&tree.body);
        reader.file
    }

    pub(in super::super) fn prefixes(&self) -> impl Iterator<Item = String> + '_ {
        self.prefixes
            .iter()
            .filter(|prefix| self.uses.iter().any(|(module, _)| module == *prefix))
            .cloned()
    }
}

impl Reader<'_> {
    fn bind(&mut self, name: &str, module: Option<String>) {
        let scope = self.scopes.last_mut().expect("module scope");
        scope.modules.insert(name.to_owned(), module);
    }

    fn lookup(&self, name: &str) -> Option<&Option<String>> {
        self.scopes
            .iter()
            .rev()
            .enumerate()
            .filter(|(index, scope)| *index == 0 || !scope.class)
            .find_map(|(_, scope)| scope.modules.get(name))
    }

    fn from(&mut self, import: &StmtImportFrom) {
        let mut module = import
            .module
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        if import.level > 0 {
            let relative = ".".repeat(import.level as usize) + &module;
            let Some(target) = resolve_relative(&relative, self.path, self.root) else {
                return;
            };
            module = prefix_package(self.package, target);
        }
        for alias in &import.names {
            let name = alias.name.as_str();
            if name == "*" {
                self.file.stars.push(module.clone());
                continue;
            }
            let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
            self.bind(local, Some(format!("{module}.{name}")));
            let binding = (module.clone(), name.to_owned());
            if self.scopes.len() == 1 {
                self.file.bindings.insert(local.to_owned(), binding.clone());
            }
            self.file.uses.insert(binding);
        }
    }

    fn declaration(&mut self, name: &str, class: bool) {
        if self.scopes.len() == 1 {
            self.file.declared.insert(name.to_owned());
        }
        self.bind(name, None);
        self.scopes.push(Scope {
            class,
            ..Scope::default()
        });
    }
}

impl<'a> Visitor<'a> for Reader<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ClassDef(class) => {
                for decorator in &class.decorator_list {
                    self.visit_decorator(decorator);
                }
                if let Some(params) = &class.type_params {
                    self.visit_type_params(params);
                }
                if let Some(args) = &class.arguments {
                    self.visit_arguments(args);
                }
                self.declaration(class.name.as_str(), true);
                self.visit_body(&class.body);
                self.scopes.pop();
            }
            Stmt::FunctionDef(function) => {
                // The parameter names only become local in the body.
                for decorator in &function.decorator_list {
                    self.visit_decorator(decorator);
                }
                if let Some(params) = &function.type_params {
                    self.visit_type_params(params);
                }
                self.visit_parameters(&function.parameters);
                if let Some(returns) = &function.returns {
                    self.visit_annotation(returns);
                }
                self.declaration(function.name.as_str(), false);
                for param in &function.parameters {
                    self.bind(param.name().as_str(), None);
                }
                self.visit_body(&function.body);
                self.scopes.pop();
            }
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    let local = alias.asname.as_ref().map_or(name, |a| a.as_str());
                    self.bind(local, Some(name.to_owned()));
                    if alias.asname.is_none() {
                        if let Some((top, _)) = name.split_once('.') {
                            self.bind(top, Some(top.to_owned()));
                            self.file.prefixes.insert(top.to_owned());
                        }
                    }
                }
            }
            Stmt::ImportFrom(import) => self.from(import),
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) if name.ctx.is_store() => self.bind(name.id.as_str(), None),
            Expr::Name(name) if name.ctx.is_load() && !self.file.stars.is_empty() => {
                if self.lookup(name.id.as_str()).is_none() {
                    self.file.uses.insert((String::new(), name.id.to_string()));
                }
            }
            Expr::Attribute(attr) => {
                let mut base = attr.value.as_ref();
                let mut parts = Vec::new();
                while let Expr::Attribute(part) = base {
                    parts.push(part.attr.as_str());
                    base = &part.value;
                }
                if let Expr::Name(name) = base {
                    let root = name.id.as_str();
                    parts.push(root);
                    parts.reverse();
                    if matches!(self.lookup(root), Some(Some(_))) {
                        if let Some(Some(module)) = self.lookup(&parts.join(".")) {
                            self.file
                                .uses
                                .insert((module.clone(), attr.attr.to_string()));
                        }
                    }
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}
