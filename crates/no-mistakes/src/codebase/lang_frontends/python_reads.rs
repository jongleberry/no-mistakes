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
pub(super) use clients::project;
pub(super) fn extract(
    file: &Path,
    tree: &ModModule,
    scope: Option<&mut super::Names>,
    inventory: &FileInventory,
) -> (Vec<PathBuf>, Vec<PathBuf>, clients::Clients) {
    let mut reads = Reads {
        clients: Default::default(),
        scope: scope.as_deref(),
        package_data: Vec::new(),
        launches: Vec::new(),
        file,
        inventory,
        imports: BTreeMap::new(),
        files: Vec::new(),
        links: Vec::new(),
        deferred: Vec::new(),
        function_scope: false,
        exceptional: false,
        protected: Vec::new(),
        loops: Default::default(),
    };
    reads.scope(&tree.body);
    reads.clients.finish(reads.imports);
    let (package_data, launches) = (reads.package_data, reads.launches);
    let result = (reads.files, reads.links, reads.clients);
    if let Some(scope) = scope {
        scope.package_data = package_data;
        scope.launches = launches;
    }
    result
}

struct Reads<'a, 'ast> {
    clients: clients::Clients,
    package_data: Vec<PathBuf>,
    launches: Vec<Launch>,
    scope: Option<&'a super::Names>,
    deferred: Vec<&'ast StmtFunctionDef>,
    function_scope: bool,
    exceptional: bool,
    protected: Vec<Bindings>,
    loops: LoopExits,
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
                self.imports
                    .insert(parameter.name().to_string(), "<parameter>".into());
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
    fn visit_body(&mut self, body: &'a [Stmt]) {
        self.statements(body);
    }

    fn visit_decorator(&mut self, decorator: &'a ruff_python_ast::Decorator) {
        // A route decorator registers a handler. Its arguments can still make requests.
        walk_expr(self, &decorator.expression);
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Break(_) | Stmt::Continue(_) => self.record_jump(stmt.is_break_stmt()),
            Stmt::Assign(_) | Stmt::AnnAssign(_) => self.assignment(stmt),
            Stmt::If(branch) => self.conditional(branch),
            Stmt::With(branch) => self.with_branches(branch),
            Stmt::Try(branch) => self.try_branches(branch),
            Stmt::Match(branch) => self.match_branches(branch),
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
            Stmt::ImportFrom(import) => self.bind_from_import(import),
            Stmt::AugAssign(a) => self.augment(stmt, a),
            Stmt::For(_) | Stmt::While(_) => self.loop_bindings(stmt),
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
                self.bind_class(c, outer);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_with_item(&mut self, item: &'a ruff_python_ast::WithItem) {
        let factory = self.factory(&item.context_expr);
        ruff_python_ast::visitor::walk_with_item(self, item);
        if let Some(target) = item.optional_vars.as_deref() {
            self.bind_client(
                Some(factory.unwrap_or_else(|| "<context>".into())),
                std::slice::from_ref(target),
            );
        }
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        walk_pattern(self, pattern);
        if let Some(name) = pattern.capture_name() {
            self.hide(name.as_str());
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
        if matches!(expr, Expr::Attribute(a) if a.ctx == ExprContext::Del) {
            if let Some(key) = clients::binding(expr) {
                self.imports.remove(&key);
            }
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
            self.read_or_launch(call);
        }
        walk_expr(self, expr);
    }
}

include!("python_launches.rs");
include!("python_read_paths.rs");
include!("python_read_branches.rs");
include!("python_read_exits.rs");
