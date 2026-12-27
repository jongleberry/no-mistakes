//! Only paths anchored at the source file have a known base independently
//! of the directory from which Python starts.
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::FileInventory;
use ruff_python_ast::visitor::{walk_expr, walk_parameter, walk_pattern, walk_stmt, Visitor};
use ruff_python_ast::{
    ExceptHandler, Expr, ExprCall, ExprContext, ModModule, Operator, Parameter, Pattern, Stmt,
    StmtFunctionDef,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[path = "python_clients.rs"]
mod clients;

pub(super) fn extract(
    file: &Path,
    tree: &ModModule,
    inventory: &FileInventory,
) -> (Vec<PathBuf>, Vec<PathBuf>, clients::Clients) {
    let mut reads = Reads {
        clients: Default::default(),
        file,
        inventory,
        imports: BTreeMap::new(),
        files: Vec::new(),
        links: Vec::new(),
        deferred: Vec::new(),
        function_scope: false,
    };
    reads.scope(&tree.body);
    (reads.files, reads.links, reads.clients)
}

struct Reads<'a, 'ast> {
    clients: clients::Clients,
    deferred: Vec<&'ast StmtFunctionDef>,
    function_scope: bool,
    file: &'a Path,
    inventory: &'a FileInventory,
    imports: BTreeMap<String, String>,
    files: Vec<PathBuf>,
    links: Vec<PathBuf>,
}

impl<'a> Reads<'_, 'a> {
    // Evaluate defaults and decorators at definition time. Test functions
    // and methods look globals up after their module has finished loading.
    fn scope(&mut self, body: &'a [Stmt]) {
        self.visit_body(body);
        for func in std::mem::take(&mut self.deferred) {
            let outer = self.imports.clone();
            for parameter in &func.parameters {
                self.hide(parameter.name().as_str());
            }
            self.bind_django_client(func);
            let outer_function = std::mem::replace(&mut self.function_scope, true);
            self.scope(&func.body);
            self.function_scope = outer_function;
            self.imports = outer;
        }
    }
}

impl<'a> Visitor<'a> for Reads<'_, 'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Assign(a) => {
                let factory = self.factory(&a.value);
                walk_stmt(self, stmt);
                self.bind_client(factory, &a.targets);
            }
            Stmt::If(branch) => self.conditional(branch),
            // Annotation-only names in modules and classes keep their runtime
            // value. Inside a function the same syntax declares a local.
            Stmt::AnnAssign(a)
                if !self.function_scope
                    && a.value.is_none()
                    && matches!(a.target.as_ref(), Expr::Name(_)) =>
            {
                self.visit_annotation(&a.annotation);
            }
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    let top = name.split('.').next().unwrap_or(name);
                    let (local, target) = alias
                        .asname
                        .as_ref()
                        .map_or((top, top), |n| (n.as_str(), name));
                    self.imports.insert(local.into(), target.into());
                }
            }
            Stmt::ImportFrom(import) => {
                for alias in &import.names {
                    let local = alias.asname.as_ref().unwrap_or(&alias.name);
                    if let Some(module) = import.module.as_ref().filter(|_| import.level == 0) {
                        self.imports
                            .insert(local.to_string(), format!("{module}.{}", alias.name));
                    } else {
                        self.hide(local.as_str());
                    }
                }
            }
            Stmt::FunctionDef(f) => {
                for decorator in &f.decorator_list {
                    self.visit_decorator(decorator);
                }
                let outer = self.imports.clone();
                self.visit_parameters(&f.parameters);
                self.imports = outer;
                self.hide(f.name.as_str());
                self.deferred.push(f);
            }
            Stmt::ClassDef(c) => {
                self.django_methods(c);
                self.hide(c.name.as_str());
                let outer = self.imports.clone();
                let outer_function = std::mem::replace(&mut self.function_scope, false);
                walk_stmt(self, stmt);
                self.function_scope = outer_function;
                self.imports = outer;
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_with_item(&mut self, item: &'a ruff_python_ast::WithItem) {
        let factory = self.factory(&item.context_expr);
        ruff_python_ast::visitor::walk_with_item(self, item);
        if let Some(target) = item.optional_vars.as_deref() {
            self.bind_client(factory, std::slice::from_ref(target));
        }
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        walk_pattern(self, pattern);
        if let Some(name) = pattern.capture_name() {
            self.hide(name.as_str());
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(handler) = handler;
        if let Some(expr) = &handler.type_ {
            self.visit_expr(expr);
        }
        if let Some(name) = &handler.name {
            self.hide(name.as_str());
        }
        self.visit_body(&handler.body);
        if let Some(name) = &handler.name {
            self.delete(name.as_str());
        }
    }

    fn visit_parameter(&mut self, parameter: &'a Parameter) {
        walk_parameter(self, parameter);
        self.hide(parameter.name.as_str());
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if matches!(
            expr,
            Expr::Lambda(_)
                | Expr::ListComp(_)
                | Expr::SetComp(_)
                | Expr::DictComp(_)
                | Expr::Generator(_)
        ) {
            let outer = self.imports.clone();
            walk_expr(self, expr);
            self.imports = outer;
            return;
        }
        if let Expr::Name(name) = expr {
            match name.ctx {
                ExprContext::Store => self.hide(name.id.as_str()),
                ExprContext::Del => self.delete(name.id.as_str()),
                _ => {}
            }
        }
        if let Expr::Call(call) = expr {
            self.client_call(call);
            let start = self.links.len();
            if let Some(path) = self.read(call) {
                self.files.push(normalize_path(&path));
            } else {
                // Discard partial paths when an operand was dynamic.
                self.links.truncate(start);
            }
        }
        walk_expr(self, expr);
    }
}

include!("python_read_paths.rs");
include!("python_read_branches.rs");
