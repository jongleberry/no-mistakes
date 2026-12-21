use super::bindings::{self as b, Binding, Scope};
use super::calls::find_calls;
use no_mistakes_dynamodb_engine::python::bindings::{hide_params, hide_target};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::{ExceptHandler, Expr, ModModule, Stmt};

pub(super) type Violation = (usize, &'static str, Option<String>);

pub(super) fn violations(
    module: &ModModule,
    source: &str,
    targets: &Targets<'_>,
) -> Vec<Violation> {
    let mut walker = Walker {
        source,
        targets,
        out: Vec::new(),
    };
    walker.stmts(&module.body, &mut Scope::new(), false);
    walker.out.sort();
    walker.out.dedup();
    walker.out
}

struct Walker<'a, 'b> {
    source: &'a str,
    targets: &'a Targets<'b>,
    out: Vec<Violation>,
}

impl Walker<'_, '_> {
    fn stmts(&mut self, body: &[Stmt], scope: &mut Scope, in_tx: bool) {
        for stmt in body {
            self.stmt(stmt, scope, in_tx);
        }
    }

    fn stmt(&mut self, stmt: &Stmt, scope: &mut Scope, in_tx: bool) {
        match stmt {
            Stmt::Import(node) => b::apply_import(node, scope, self.targets),
            Stmt::ImportFrom(node) => b::apply_import_from(node, scope, self.targets),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                self.visit_binding_stmt(stmt, scope, in_tx);
            }
            Stmt::FunctionDef(node) => self.visit_function(node, scope, in_tx),
            Stmt::ClassDef(node) => {
                if !in_tx {
                    self.stmts(&node.body, &mut scope.clone(), false);
                }
                scope.remove(node.name.as_str());
            }
            Stmt::With(node) => self.visit_with(node, scope, in_tx),
            Stmt::If(node) => self.visit_if(node, scope, in_tx),
            Stmt::For(node) => self.visit_for(node, scope, in_tx),
            Stmt::While(node) => self.visit_while(node, scope, in_tx),
            Stmt::Try(node) => self.visit_try(node, scope, in_tx),
            Stmt::Match(node) => self.visit_match(node, scope, in_tx),
            Stmt::Expr(node) if in_tx => self.expr(&node.value, scope),
            Stmt::Return(node) if in_tx => {
                if let Some(val) = &node.value {
                    self.expr(val, scope);
                }
            }
            _ => {}
        }
    }

    fn visit_binding_stmt(&mut self, stmt: &Stmt, scope: &mut Scope, in_tx: bool) {
        let maybe_expr = |w: &mut Self, expr: &Expr, s: &Scope| {
            if in_tx {
                w.expr(expr, s);
            }
        };
        match stmt {
            Stmt::Assign(node) => {
                maybe_expr(self, &node.value, scope);
                let bound = b::resolve_expr(&node.value, scope);
                node.targets
                    .iter()
                    .for_each(|t| b::assign(t, bound.clone(), scope));
            }
            Stmt::AnnAssign(node) => {
                let bound = node.value.as_ref().and_then(|val| {
                    maybe_expr(self, val, scope);
                    b::resolve_expr(val, scope)
                });
                b::assign(&node.target, bound, scope);
            }
            Stmt::AugAssign(node) => {
                maybe_expr(self, &node.value, scope);
                hide_target(&node.target, scope);
            }
            Stmt::Delete(node) => node.targets.iter().for_each(|t| hide_target(t, scope)),
            _ => {}
        }
    }

    fn visit_for(&mut self, node: &ruff_python_ast::StmtFor, scope: &mut Scope, in_tx: bool) {
        if in_tx {
            self.expr(&node.iter, scope);
        }
        let mut inner = scope.clone();
        hide_target(&node.target, &mut inner);
        self.stmts(&node.body, &mut inner, in_tx);
        self.stmts(&node.orelse, &mut scope.clone(), in_tx);
    }

    fn visit_while(&mut self, node: &ruff_python_ast::StmtWhile, scope: &mut Scope, in_tx: bool) {
        if in_tx {
            self.expr(&node.test, scope);
        }
        self.stmts(&node.body, &mut scope.clone(), in_tx);
        self.stmts(&node.orelse, &mut scope.clone(), in_tx);
    }

    fn visit_match(&mut self, node: &ruff_python_ast::StmtMatch, scope: &mut Scope, in_tx: bool) {
        if in_tx {
            self.expr(&node.subject, scope);
        }
        node.cases
            .iter()
            .for_each(|case| self.stmts(&case.body, &mut scope.clone(), in_tx));
    }

    fn visit_function(
        &mut self,
        node: &ruff_python_ast::StmtFunctionDef,
        scope: &mut Scope,
        in_tx: bool,
    ) {
        let task_name = b::task_decorator_name(&node.decorator_list, &node.name, scope);
        if in_tx {
            node.decorator_list
                .iter()
                .for_each(|d| self.expr(&d.expression, scope));
        } else {
            let tx = node
                .decorator_list
                .iter()
                .any(|d| b::is_tx_boundary(&d.expression, scope, self.targets));
            let mut inner = scope.clone();
            hide_params(&node.parameters, &mut inner);
            self.stmts(&node.body, &mut inner, tx);
        }
        scope.remove(node.name.as_str());
        if let Some(name) = task_name {
            scope.insert(node.name.to_string(), Binding::Task(name));
        }
    }

    fn visit_with(&mut self, node: &ruff_python_ast::StmtWith, scope: &mut Scope, in_tx: bool) {
        let mut inner = scope.clone();
        let mut enters_tx = in_tx;
        for item in &node.items {
            if in_tx {
                self.expr(&item.context_expr, &inner);
            }
            enters_tx |= b::is_tx_boundary(&item.context_expr, &inner, self.targets);
            if let Some(var) = &item.optional_vars {
                hide_target(var, &mut inner);
            }
        }
        self.stmts(&node.body, &mut inner, enters_tx);
    }

    fn visit_if(&mut self, node: &ruff_python_ast::StmtIf, scope: &mut Scope, in_tx: bool) {
        if in_tx {
            self.expr(&node.test, scope);
        }
        self.stmts(&node.body, &mut scope.clone(), in_tx);
        for clause in &node.elif_else_clauses {
            if in_tx {
                if let Some(test) = &clause.test {
                    self.expr(test, scope);
                }
            }
            self.stmts(&clause.body, &mut scope.clone(), in_tx);
        }
    }

    fn visit_try(&mut self, node: &ruff_python_ast::StmtTry, scope: &mut Scope, in_tx: bool) {
        for body in [&node.body, &node.orelse, &node.finalbody] {
            self.stmts(body, &mut scope.clone(), in_tx);
        }
        for handler in &node.handlers {
            let ExceptHandler::ExceptHandler(h) = handler;
            let mut inner = scope.clone();
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            self.stmts(&h.body, &mut inner, in_tx);
        }
    }

    fn expr(&mut self, expr: &Expr, scope: &Scope) {
        find_calls(self.source, self.targets, expr, scope, &mut self.out);
    }
}
