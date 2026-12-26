//! Jinja can choose the template name dynamically. A literal search directory
//! still bounds the files that the test or its fixture can load.
use super::Fixtures;
use crate::codebase::ts_resolver::normalize_path;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ModModule, Stmt};
mod assignments;
mod branches;
mod deferred;
mod fixtures;
mod inheritance;
mod paths;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Paths = BTreeMap<String, BTreeSet<PathBuf>>;
#[derive(Clone, Default, PartialEq)]
struct Bindings {
    imports: BTreeMap<String, BTreeSet<String>>,
    paths: Paths,
    attributes: Paths,
}

#[derive(Default)]
struct Loader<'a> {
    scope: Bindings,
    functions: BTreeMap<String, Vec<deferred::Helper<'a>>>,
    frames: Vec<Bindings>,
    names: super::names::Names,
    calls: usize,
    returns: Bindings,
    results: BTreeSet<PathBuf>,
    providers: Paths,
    classes: BTreeMap<String, usize>,
    definitions: Vec<inheritance::Class<'a>>,
    in_class: bool,
    deferred: Vec<deferred::Body<'a>>,
    loop_passes: usize,
    breaks: Bindings,
    continues: Bindings,
    file: PathBuf,
    roots: BTreeSet<PathBuf>,
}

pub(super) fn directories(path: &Path, module: &ModModule) -> BTreeSet<PathBuf> {
    let mut loader = Loader {
        file: path.to_owned(),
        names: super::names::Names::read(&module.body),
        ..Default::default()
    };
    loader.execute(&module.body);
    loader.roots
}

impl<'a> Visitor<'a> for Loader<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ImportFrom(import) if import.level == 0 => {
                if let Some(module) = &import.module {
                    for alias in &import.names {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name);
                        self.scope.imports.insert(
                            local.to_string(),
                            BTreeSet::from([format!("{module}.{}", alias.name)]),
                        );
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
                        .insert(local.to_owned(), BTreeSet::from([target.to_owned()]));
                }
            }
            Stmt::Assign(assign) => {
                // The loader in the initializer still sees the previous binding.
                walk_stmt(self, stmt);
                self.assign(&assign.targets, &assign.value);
                return;
            }
            Stmt::AnnAssign(assign) => {
                walk_stmt(self, stmt);
                if let Some(value) = &assign.value {
                    self.bind(&assign.target, self.paths_for(value));
                }
                return;
            }
            Stmt::If(_) | Stmt::Try(_) | Stmt::Match(_) | Stmt::For(_) | Stmt::While(_) => {
                self.branches(stmt);
                return;
            }
            Stmt::Return(exit) => {
                self.returns.merge(self.scope.clone());
                if let Some(value) = &exit.value {
                    self.results.extend(self.paths_for(value));
                }
            }
            Stmt::Break(_) => self.breaks.merge(self.scope.clone()),
            Stmt::Continue(_) => self.continues.merge(self.scope.clone()),
            Stmt::ClassDef(class) => {
                let outer = std::mem::replace(&mut self.in_class, true);
                let saved = self.scope.clone();
                self.scope.attributes.clear();
                self.frames.push(saved.clone());
                let first = self.deferred.len();
                walk_stmt(self, stmt);
                let methods = self.deferred.split_off(first);
                let attributes = std::mem::take(&mut self.scope.attributes);
                self.frames.pop();
                self.in_class = outer;
                self.defer_class(class, attributes, methods);
                self.scope = saved;
                return;
            }
            Stmt::FunctionDef(function) => {
                for decorator in &function.decorator_list {
                    self.visit_decorator(decorator);
                }
                self.visit_parameters(&function.parameters);
                self.defer_function(function);
                return;
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn visit_comprehension(&mut self, part: &'a ruff_python_ast::Comprehension) {
        self.visit_expr(&part.iter);
        self.bind_iteration(&part.target, &part.iter);
        for condition in &part.ifs {
            self.visit_expr(condition);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if matches!(
            expr,
            Expr::ListComp(_) | Expr::SetComp(_) | Expr::DictComp(_) | Expr::Generator(_)
        ) {
            let saved = self.scope.clone();
            walk_expr(self, expr);
            self.scope = saved;
            return;
        }
        if let Expr::Yield(item) = expr {
            if let Some(value) = &item.value {
                self.results.extend(self.paths_for(value));
            }
        }
        if matches!(expr, Expr::Yield(_) | Expr::YieldFrom(_)) {
            self.returns.merge(self.scope.clone());
        }
        if let Expr::Call(call) = expr {
            if let Expr::Name(name) = call.func.as_ref() {
                self.call_helper(name.id.as_str(), &call.arguments);
            }
            if self.named(&call.func, "jinja2.FileSystemLoader")
                || self.named(&call.func, "jinja2.loaders.FileSystemLoader")
            {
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

pub(in crate::codebase::lang_frontends) fn users(
    fixtures: &BTreeMap<PathBuf, Fixtures>,
    packages: &[PathBuf],
) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut by_root = BTreeMap::<_, Vec<_>>::new();
    let packages: BTreeSet<_> = packages.iter().map(PathBuf::as_path).collect();
    for (file, fixture) in fixtures {
        for dir in &fixture.templates {
            if dir.ancestors().any(|parent| packages.contains(parent)) {
                by_root.entry(dir.clone()).or_default().push(file.clone());
            }
        }
    }
    by_root
}
