//! Jinja can choose the template name dynamically. A literal search directory
//! still bounds the files that the test or its fixture can load.
use super::Fixtures;
use crate::codebase::ts_resolver::normalize_path;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ModModule, Stmt};
mod paths;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Paths = BTreeMap<String, BTreeSet<PathBuf>>;
#[derive(Clone, Default)]
struct Bindings {
    imports: BTreeMap<String, String>,
    paths: Paths,
    attributes: Paths,
}

#[derive(Default)]
struct Loader {
    scope: Bindings,
    enclosing: Option<Bindings>,
    file: PathBuf,
    roots: BTreeSet<PathBuf>,
}

pub(super) fn directories(path: &Path, module: &ModModule) -> BTreeSet<PathBuf> {
    let mut loader = Loader {
        file: path.to_owned(),
        ..Default::default()
    };
    loader.visit_body(&module.body);
    loader.roots
}

impl<'a> Visitor<'a> for Loader {
    // pytest invokes tests and fixtures after module and class initialization.
    // Process the bindings in each body before entering deferred scopes.
    fn visit_body(&mut self, body: &'a [Stmt]) {
        let deferred = |stmt: &Stmt| matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_));
        for stmt in body.iter().filter(|stmt| !deferred(stmt)) {
            self.visit_stmt(stmt);
        }
        for stmt in body.iter().filter(|stmt| deferred(stmt)) {
            self.visit_stmt(stmt);
        }
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ImportFrom(import) if import.level == 0 => {
                if let Some(module) = &import.module {
                    for alias in &import.names {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name);
                        self.scope
                            .imports
                            .insert(local.to_string(), format!("{module}.{}", alias.name));
                    }
                }
            }
            Stmt::Import(import) => {
                for alias in &import.names {
                    let module = alias.name.as_str();
                    let (local, target) = if let Some(name) = &alias.asname {
                        (name.as_str(), module)
                    } else {
                        let top = module.split('.').next().unwrap_or(module);
                        (top, top)
                    };
                    self.scope
                        .imports
                        .insert(local.to_owned(), target.to_owned());
                }
            }
            Stmt::Assign(assign) => {
                // The loader in the initializer still sees the previous binding.
                walk_stmt(self, stmt);
                let paths = self.paths_for(&assign.value);
                for target in &assign.targets {
                    self.bind(target, paths.clone());
                }
                return;
            }
            Stmt::AnnAssign(assign) => {
                walk_stmt(self, stmt);
                if let Some(value) = &assign.value {
                    self.bind(&assign.target, self.paths_for(value));
                }
                return;
            }
            Stmt::If(branch) => {
                self.visit_expr(&branch.test);
                let initial = self.scope.clone();
                self.visit_body(&branch.body);
                let mut merged = self.scope.clone();
                let mut has_else = false;
                for clause in &branch.elif_else_clauses {
                    self.scope = initial.clone();
                    if let Some(test) = &clause.test {
                        self.visit_expr(test);
                    } else {
                        has_else = true;
                    }
                    self.visit_body(&clause.body);
                    merged.merge(self.scope.clone());
                }
                if !has_else {
                    merged.merge(initial);
                }
                self.scope = merged;
                return;
            }
            Stmt::ClassDef(_) | Stmt::FunctionDef(_) => {
                let saved = self.scope.clone();
                let outer = self.enclosing.take();
                if let Some(parent) = &outer {
                    // Method locals inherit globals, not the class namespace.
                    self.scope = parent.clone();
                    self.scope.attributes = saved.paths.clone();
                }
                if matches!(stmt, Stmt::ClassDef(_)) {
                    self.enclosing = Some(self.scope.clone());
                    self.scope.attributes.clear();
                }
                walk_stmt(self, stmt);
                self.scope = saved;
                self.enclosing = outer;
                return;
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            if matches!(
                self.name(&call.func).as_deref(),
                Some("jinja2.FileSystemLoader" | "jinja2.loaders.FileSystemLoader")
            ) {
                if let Some(arg) = call.arguments.find_argument("searchpath", 0) {
                    for root in self.paths_for(arg.value()) {
                        self.roots.insert(normalize_path(&root));
                    }
                }
            }
        }
        walk_expr(self, expr);
    }
}

impl Bindings {
    fn merge(&mut self, other: Self) {
        self.imports.extend(other.imports);
        for (key, values) in other.attributes {
            self.attributes.entry(key).or_default().extend(values);
        }
        for (key, values) in other.paths {
            self.paths.entry(key).or_default().extend(values);
        }
    }
}

impl Loader {
    fn bind(&mut self, target: &Expr, paths: BTreeSet<PathBuf>) {
        if let Expr::Name(name) = target {
            self.scope.imports.remove(name.id.as_str());
            self.scope.paths.insert(name.id.to_string(), paths);
        } else if let Expr::Attribute(attr) = target {
            if matches!(attr.value.as_ref(), Expr::Name(n) if n.id.as_str() == "self") {
                self.scope.attributes.insert(attr.attr.to_string(), paths);
            }
        }
    }
}

pub(in crate::codebase::lang_frontends) fn users(
    fixtures: &BTreeMap<PathBuf, Fixtures>,
    packages: &[PathBuf],
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut by_root = BTreeMap::<_, Vec<_>>::new();
    let packages: BTreeSet<_> = packages.iter().map(PathBuf::as_path).collect();
    for (file, fixture) in fixtures {
        for dir in &fixture.templates {
            let owning = file.ancestors().find(|parent| packages.contains(parent));
            if owning.is_some_and(|pkg| dir.starts_with(pkg) && dir != pkg) {
                by_root.entry(dir.clone()).or_default().push(file.clone());
            }
        }
    }
    by_root
}
