use ruff_python_ast::visitor::{walk_except_handler, walk_expr, walk_pattern, walk_stmt, Visitor};
use ruff_python_ast::{Alias, Comprehension, ExceptHandler, Expr, ExprContext, Pattern, Stmt};

pub(super) fn shadows(body: &[Stmt], module: bool) -> Vec<String> {
    let mut visitor = Bindings {
        module,
        ..Bindings::default()
    };
    visitor.visit_body(body);
    visitor.names
}

#[derive(Default)]
struct Bindings {
    names: Vec<String>,
    module: bool,
    compound: bool,
}

impl<'a> Visitor<'a> for Bindings {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::FunctionDef(def) => {
                if !self.module || self.compound || !def.decorator_list.is_empty() {
                    self.names.push(def.name.to_string());
                }
            }
            Stmt::ClassDef(def) => self.names.push(def.name.to_string()),
            Stmt::Global(stmt) => self
                .names
                .extend(stmt.names.iter().map(ToString::to_string)),
            Stmt::Nonlocal(stmt) => self
                .names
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
        let name = match node {
            Pattern::MatchAs(pattern) => pattern.name.as_ref(),
            Pattern::MatchStar(pattern) => pattern.name.as_ref(),
            Pattern::MatchMapping(pattern) => pattern.rest.as_ref(),
            _ => None,
        };
        self.names.extend(name.map(ToString::to_string));
        walk_pattern(self, node);
    }

    fn visit_alias(&mut self, alias: &'a Alias) {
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

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Name(name) = expr {
            if matches!(name.ctx, ExprContext::Store | ExprContext::Del) {
                self.names.push(name.id.to_string());
            }
        } else if !matches!(expr, Expr::Lambda(_)) {
            walk_expr(self, expr);
        }
    }
}

pub(super) fn target_names(target: &Expr) -> Vec<String> {
    let mut visitor = Bindings::default();
    visitor.visit_expr(target);
    visitor.names
}
