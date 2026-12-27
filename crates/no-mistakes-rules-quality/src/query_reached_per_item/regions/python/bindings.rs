use ruff_python_ast::visitor::{walk_except_handler, walk_expr, walk_pattern, walk_stmt, Visitor};
use ruff_python_ast::{Alias, Comprehension, ExceptHandler, Expr, ExprContext, Pattern, Stmt};

pub(super) fn shadows(body: &[Stmt], module: bool) -> Vec<String> {
    let mut visitor = Bindings {
        module,
        ..Bindings::default()
    };
    visitor.visit_body(body);
    visitor.names.extend(visitor.globals);
    visitor.names.extend(visitor.nonlocals);
    visitor.names
}

#[derive(Default)]
struct Bindings {
    names: Vec<String>,
    module: bool,
    compound: bool,
    globals: Vec<String>,
    nonlocals: Vec<String>,
    module_writes: Vec<String>,
    enclosing_writes: Vec<String>,
}

impl Bindings {
    // Only writes escape. A nested read-only global declaration leaves the
    // module import usable elsewhere. Propagate writes through nested scopes.
    fn nested(&mut self, body: &[Stmt]) {
        let mut inner = Self::default();
        inner.visit_body(body);
        for name in inner.names {
            if inner.globals.contains(&name) {
                inner.module_writes.push(name);
            } else if inner.nonlocals.contains(&name) {
                inner.enclosing_writes.push(name);
            }
        }
        if self.module {
            self.names.extend(inner.module_writes);
        } else {
            self.module_writes.extend(inner.module_writes);
            self.names.extend(inner.enclosing_writes.iter().cloned());
            self.enclosing_writes.extend(inner.enclosing_writes);
        }
    }

    // An unaliased `import functools` or `from functools import reduce` binds
    // the stdlib reduce the scanner models, so it is not a shadow.
    fn import_binding(&mut self, alias: &Alias, stdlib: &str) {
        if alias.asname.is_none() && alias.name.as_str() == stdlib {
            // A global import still overwrites any earlier module binding.
            if self.globals.iter().any(|name| name == stdlib) {
                self.module_writes.push(stdlib.to_owned());
            }
            return;
        }
        self.names.push(alias.asname.as_ref().map_or_else(
            || {
                alias
                    .name
                    .as_str()
                    .split('.')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            },
            ToString::to_string,
        ));
    }
}

impl<'a> Visitor<'a> for Bindings {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::FunctionDef(def) => {
                self.visit_parameters(&def.parameters);
                for decorator in &def.decorator_list {
                    self.visit_decorator(decorator);
                }
                self.nested(&def.body);
                if !self.module || self.compound || !def.decorator_list.is_empty() {
                    self.names.push(def.name.to_string());
                }
            }
            Stmt::ClassDef(def) => {
                if let Some(args) = &def.arguments {
                    self.visit_arguments(args);
                }
                for decorator in &def.decorator_list {
                    self.visit_decorator(decorator);
                }
                self.nested(&def.body);
                self.names.push(def.name.to_string());
            }
            Stmt::Import(stmt) => {
                for alias in &stmt.names {
                    self.import_binding(alias, "functools");
                }
            }
            Stmt::ImportFrom(stmt) => {
                let functools = stmt.level == 0
                    && stmt
                        .module
                        .as_ref()
                        .is_some_and(|module| module.as_str() == "functools");
                for alias in &stmt.names {
                    if functools {
                        self.import_binding(alias, "reduce");
                    } else {
                        self.import_binding(alias, "");
                    }
                }
            }
            Stmt::Global(stmt) => self
                .globals
                .extend(stmt.names.iter().map(ToString::to_string)),
            Stmt::Nonlocal(stmt) => self
                .nonlocals
                .extend(stmt.names.iter().map(ToString::to_string)),
            _ => {
                let outer = self.compound;
                self.compound = true;
                walk_stmt(self, statement);
                self.compound = outer;
            }
        }
    }

    fn visit_comprehension(&mut self, node: &'a Comprehension) {
        self.visit_expr(&node.iter);
        for condition in &node.ifs {
            self.visit_expr(condition);
        }
    }

    fn visit_except_handler(&mut self, node: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(handler) = node;
        self.names
            .extend(handler.name.iter().map(ToString::to_string));
        walk_except_handler(self, node);
    }

    fn visit_pattern(&mut self, node: &'a Pattern) {
        self.names
            .extend(node.capture_name().map(ToString::to_string));
        walk_pattern(self, node);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Name(name) = expr {
            if matches!(name.ctx, ExprContext::Store | ExprContext::Del) {
                self.names.push(name.id.to_string());
            }
        } else if let Expr::Lambda(lambda) = expr {
            // Assignment expressions in defaults bind outside the lambda.
            if let Some(params) = &lambda.parameters {
                self.visit_parameters(params);
            }
        } else {
            walk_expr(self, expr);
        }
    }
}

pub(super) fn target_names(target: &Expr) -> Vec<String> {
    let mut visitor = Bindings::default();
    visitor.visit_expr(target);
    visitor.names
}

pub(super) fn yields(body: &Expr) -> bool {
    struct Probe(bool);
    impl<'a> Visitor<'a> for Probe {
        fn visit_expr(&mut self, expr: &'a Expr) {
            match expr {
                Expr::Yield(_) | Expr::YieldFrom(_) => self.0 = true,
                Expr::Lambda(_) => {}
                _ if !self.0 => walk_expr(self, expr),
                _ => {}
            }
        }
    }
    let mut probe = Probe(false);
    probe.visit_expr(body);
    probe.0
}
