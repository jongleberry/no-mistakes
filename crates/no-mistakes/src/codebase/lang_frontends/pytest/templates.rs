//! Jinja can choose the template name dynamically. A literal search directory
//! still bounds the files that the test or its fixture can load.
use super::Fixtures;
use crate::codebase::ts_resolver::normalize_path;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ModModule, Operator, Stmt};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Loader {
    imports: BTreeMap<String, String>,
    paths: BTreeMap<String, PathBuf>,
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
                        self.imports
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
                    self.imports.insert(local.to_owned(), target.to_owned());
                }
            }
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    if let Expr::Name(name) = target {
                        let value = self.path(&assign.value);
                        self.imports.remove(name.id.as_str());
                        self.paths.remove(name.id.as_str());
                        if let Some(value) = value {
                            self.paths.insert(name.id.to_string(), value);
                        }
                    }
                }
            }
            Stmt::ClassDef(_) | Stmt::FunctionDef(_) => {
                let saved = (self.imports.clone(), self.paths.clone());
                walk_stmt(self, stmt);
                (self.imports, self.paths) = saved;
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
                if let Some(root) = call
                    .arguments
                    .find_argument("searchpath", 0)
                    .and_then(|arg| self.path(arg.value()))
                {
                    self.roots.insert(normalize_path(&root));
                }
            }
        }
        walk_expr(self, expr);
    }
}

impl Loader {
    fn name(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Name(name) => self.imports.get(name.id.as_str()).cloned(),
            Expr::Attribute(attr) => Some(format!("{}.{}", self.name(&attr.value)?, attr.attr)),
            _ => None,
        }
    }

    fn path(&self, expr: &Expr) -> Option<PathBuf> {
        match expr {
            Expr::Call(call) => {
                if let Expr::Attribute(attr) = call.func.as_ref() {
                    if attr.attr.as_str() == "resolve" {
                        return self.path(&attr.value).map(|path| normalize_path(&path));
                    }
                }
                let [arg] = call.arguments.args.as_ref() else {
                    return None;
                };
                match self.name(&call.func).as_deref() {
                    Some("pathlib.Path") if matches!(arg, Expr::Name(n) if n.id.as_str()=="__file__") => {
                        Some(self.file.to_owned())
                    }
                    _ if matches!(call.func.as_ref(), Expr::Name(n) if n.id.as_str()=="str") => {
                        self.path(arg)
                    }
                    _ => None,
                }
            }
            Expr::BinOp(join) if join.op == Operator::Div => {
                let Expr::StringLiteral(name) = join.right.as_ref() else {
                    return None;
                };
                let part = Path::new(name.value.to_str());
                part.is_relative()
                    .then_some(self.path(&join.left)?.join(part))
            }
            Expr::Attribute(attr) if attr.attr.as_str() == "parent" => {
                self.path(&attr.value)?.parent().map(Path::to_owned)
            }
            Expr::Attribute(attr) if matches!(attr.value.as_ref(),Expr::Name(n) if n.id.as_str()=="self") => {
                self.paths.get(attr.attr.as_str()).cloned()
            }
            Expr::Name(name) => self.paths.get(name.id.as_str()).cloned(),
            _ => None,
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
