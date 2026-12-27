use super::{names, Writes};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Alias, Comprehension, ExceptHandler, Expr, ExprContext, Pattern, Stmt};
use ruff_text_size::Ranged;

impl<'a> Visitor<'a> for Writes<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let previous = self.guard;
        match stmt {
            Stmt::FunctionDef(def) => self.bind(def.name.as_str()),
            Stmt::ClassDef(def) => self.bind(def.name.as_str()),
            Stmt::Global(node) => self.globals.extend(node.names.iter().map(|id| id.as_str())),
            Stmt::Nonlocal(node) => self
                .nonlocals
                .extend(node.names.iter().map(|id| id.as_str())),
            Stmt::If(_) | Stmt::Try(_) if self.guard.is_none() => {
                self.guard = Some(stmt.end().to_u32());
            }
            Stmt::Import(_) | Stmt::ImportFrom(_) if self.guard.is_some() => {
                names::import_statement(&mut self.imports, stmt);
            }
            _ => {}
        }
        if let Stmt::Import(import) = stmt {
            for alias in &import.names {
                if alias.asname.is_none() {
                    let root = names::alias_name(alias);
                    self.packages.entry(root).or_insert(alias.start().to_u32());
                    if let Some(end) = self.guard {
                        self.ends.insert(root, end);
                    }
                } else {
                    self.visit_alias(alias);
                }
            }
            return;
        }
        // Decorators, defaults and bases are evaluated in the enclosing scope.
        self.nested = matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_));
        visitor::walk_stmt(self, stmt);
        self.nested = false;
        self.guard = previous;
    }

    fn visit_body(&mut self, body: &'a [Stmt]) {
        if !self.nested {
            visitor::walk_body(self, body);
        }
    }

    fn visit_alias(&mut self, alias: &'a Alias) {
        let name = names::alias_name(alias);
        self.bind(name);
        if let Some(end) = self.guard {
            self.ends.insert(name, end);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) if matches!(name.ctx, ExprContext::Store | ExprContext::Del) => {
                self.bind(name.id.as_str());
            }
            Expr::Attribute(node) if !node.ctx.is_load() => {
                self.mutations.push(expr);
                visitor::walk_expr(self, expr);
            }
            Expr::Subscript(node) if !node.ctx.is_load() => {
                self.mutations.push(expr);
                visitor::walk_expr(self, expr);
            }
            Expr::Lambda(lambda) => {
                if let Some(parameters) = &lambda.parameters {
                    self.visit_parameters(parameters);
                }
            }
            _ => visitor::walk_expr(self, expr),
        }
    }

    fn visit_comprehension(&mut self, generator: &'a Comprehension) {
        // The iteration target is local to the comprehension. A walrus in
        // the iterable, filters or result still binds in the enclosing scope.
        self.visit_expr(&generator.iter);
        for test in &generator.ifs {
            self.visit_expr(test);
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(node) = handler;
        if let Some(name) = &node.name {
            self.bind(name.as_str());
        }
        visitor::walk_except_handler(self, handler);
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        if let Some(name) = pattern.capture_name() {
            self.bind(name.as_str());
        }
        visitor::walk_pattern(self, pattern);
    }
}
