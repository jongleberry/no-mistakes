//! Keep local imports and shadowing inside the scope that binds them.
use super::super::imports::{prefix_package, resolve_relative};
use super::Names;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_text_size::Ranged;
include!("python_expressions.rs");
include!("python_branches.rs");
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
    deferred: Vec<Deferred<'a>>,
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
        source: &str,
    ) -> Self {
        let mut reader = Reader {
            file: Self {
                newlines: memchr::memchr_iter(b'\n', source.as_bytes()).collect(),
                ..Self::default()
            },
            deferred: Vec::new(),
            scopes: vec![Scope::default()],
            path,
            package,
            root,
        };
        reader.visit_body(&tree.body);
        reader.finish_scope();
        reader.file.newlines = Vec::new();
        reader.file
    }
}

impl Reader<'_> {
    fn bind(&mut self, name: &str, module: Option<String>) {
        if self.scopes.len() == 1 {
            self.file.uncertain.remove(name);
            self.file.bindings.remove(name);
            self.file.declared.remove(name);
            self.file
                .bound
                .insert(name.to_owned(), self.file.stars.len());
        }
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
            if import.module.is_none() {
                self.file.relative.insert(module.clone());
            }
        }
        if import.module.is_some() {
            self.file.import(module.clone(), None, import.level == 0);
        }
        for alias in &import.names {
            let name = alias.name.as_str();
            if name == "*" {
                self.file.stars.push(module.clone());
                continue;
            }
            self.file.import(
                format!("{module}.{name}"),
                alias.asname.as_ref(),
                import.level == 0,
            );
            let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
            self.bind(local, Some(format!("{module}.{name}")));
            let binding = (module.clone(), name.to_owned());
            if self.scopes.len() == 1 {
                self.file.bindings.insert(local.to_owned(), binding.clone());
            }
            self.file.record(binding, alias.start().to_usize());
        }
    }

    fn declaration(&mut self, name: &str) {
        self.bind(name, None);
        if self.scopes.len() == 1 {
            self.file.declared.insert(name.to_owned());
        }
    }
}

impl<'a> Visitor<'a> for Reader<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if self.scopes.len() == 1 {
            self.file.exports.statement(stmt);
        }
        match stmt {
            Stmt::Try(block) => self.try_block(block),
            Stmt::Match(block) => self.match_block(block),
            Stmt::If(branch) => self.conditional(branch),
            Stmt::Global(global) => self.global(global),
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
                self.scopes.push(Scope {
                    class: true,
                    ..Scope::default()
                });
                self.visit_body(&class.body);
                self.scopes.pop();
                self.declaration(class.name.as_str());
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
                self.declaration(function.name.as_str());
                self.deferred.push(Deferred::Function(function));
            }
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    let local = alias.asname.as_ref().map_or(name, |a| a.as_str());
                    self.file
                        .import(name.to_owned(), alias.asname.as_ref(), true);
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

    fn visit_except_handler(&mut self, handler: &'a ruff_python_ast::ExceptHandler) {
        self.handler(handler);
    }

    fn visit_pattern(&mut self, pattern: &'a ruff_python_ast::Pattern) {
        self.pattern(pattern);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        self.expression(expr);
    }
}
