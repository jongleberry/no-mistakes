use super::extract_held_client_flow_control::loop_body;
use super::extract_held_client_release::release_statement_name;
use super::ImportCollector;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Statement, SwitchStatement};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

pub(super) fn collect_release_names(statements: &[Statement<'_>], names: &mut Vec<String>) {
    for stmt in statements {
        if let Some(name) = release_statement_name(stmt) {
            names.push(name.to_owned());
        }
        match stmt {
            Statement::BlockStatement(block) => collect_release_names(&block.body, names),
            Statement::IfStatement(if_stmt) => {
                collect_release_names(std::slice::from_ref(&if_stmt.consequent), names);
                if let Some(alt) = &if_stmt.alternate {
                    collect_release_names(std::slice::from_ref(alt), names);
                }
            }
            Statement::TryStatement(try_stmt) => {
                collect_release_names(&try_stmt.block.body, names);
                if let Some(handler) = &try_stmt.handler {
                    collect_release_names(&handler.body.body, names);
                }
                if let Some(finalizer) = &try_stmt.finalizer {
                    collect_release_names(&finalizer.body, names);
                }
            }
            Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_) => {
                if let Some(body) = loop_body(stmt) {
                    collect_release_names(std::slice::from_ref(body), names);
                }
            }
            Statement::SwitchStatement(switch_stmt) => {
                for case in &switch_stmt.cases {
                    collect_release_names(&case.consequent, names);
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
pub(super) struct Local {
    name: String,
    initialized_at: u32,
}

#[derive(Clone)]
pub(super) struct Guard<'a> {
    pub(super) locals: Vec<Local>,
    pub(super) blocked: Vec<String>,
    pub(super) nonthrowing: Option<u32>,
    pub(super) in_try: bool,
    pub(super) name: &'a str,
    pub(super) collector: &'a ImportCollector,
}

impl Guard<'_> {
    pub(super) fn for_loop(&self, stmt: &Statement<'_>) -> Self {
        let mut scoped = self.clone();
        let names = super::extract_held_client_flow_control::loop_head::names(stmt);
        scoped.blocked.extend(names.into_iter().map(str::to_owned));
        scoped
    }

    pub(super) fn releases_capture(&self, target: &str) -> bool {
        target == self.name && self.unshadowed(target)
    }

    pub(super) fn unshadowed(&self, target: &str) -> bool {
        !self.locals.iter().any(|local| local.name == target)
            && !self.blocked.iter().any(|name| name == target)
    }

    pub(super) fn scoped(&self, statements: &[Statement<'_>]) -> Self {
        let mut scoped = self.clone();
        for stmt in statements {
            if let Statement::VariableDeclaration(decl) = stmt {
                if !decl.kind.is_var() {
                    for item in &decl.declarations {
                        for id in item.id.get_binding_identifiers() {
                            scoped.locals.push(Local {
                                name: id.name.to_string(),
                                initialized_at: item.span.end,
                            });
                        }
                    }
                }
            }
            if let Statement::ClassDeclaration(class) = stmt {
                if let Some(id) = &class.id {
                    scoped.locals.push(Local {
                        name: id.name.to_string(),
                        initialized_at: class.span.end,
                    });
                }
            }
        }
        scoped
    }

    pub(super) fn scoped_switch(&self, switch_stmt: &SwitchStatement<'_>) -> Self {
        let mut scoped = self.clone();
        for case in &switch_stmt.cases {
            for stmt in &case.consequent {
                match stmt {
                    Statement::VariableDeclaration(decl) if !decl.kind.is_var() => {
                        for item in &decl.declarations {
                            for id in item.id.get_binding_identifiers() {
                                scoped.blocked.push(id.name.to_string());
                            }
                        }
                    }
                    Statement::ClassDeclaration(class) => {
                        if let Some(id) = &class.id {
                            scoped.blocked.push(id.name.to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
        scoped
    }

    fn safe_read(&self, expr: &Expression<'_>, at: u32) -> bool {
        let mut expr = unwrap_ts_wrappers(expr);
        while let Expression::UnaryExpression(unary) = expr {
            if unary.operator != oxc_syntax::operator::UnaryOperator::LogicalNot {
                return false;
            }
            expr = unwrap_ts_wrappers(&unary.argument);
        }
        if let Expression::Identifier(id) = expr {
            let name = id.name.as_str();
            if self.blocked.iter().any(|local| local == name) {
                return false;
            }
            if let Some(local) = self.locals.iter().rev().find(|local| local.name == name) {
                return local.initialized_at <= at;
            }
            return self
                .collector
                .callee_binding_scope(name)
                .and_then(|scope| self.collector.value_parameter_indexes.get(&scope))
                .is_some_and(|params| params.contains_key(name));
        }
        expr.is_literal()
    }

    pub(super) fn may_throw(&self, stmt: &Statement<'_>) -> bool {
        match stmt {
            Statement::IfStatement(branch) => {
                !self.safe_read(&branch.test, branch.test.span().start)
            }
            Statement::ClassDeclaration(class)
                if super::extract_held_client_class::eager_evaluation_may_throw(class) =>
            {
                true
            }
            Statement::VariableDeclaration(decl) if decl.kind.is_using() => true,
            Statement::VariableDeclaration(decl) => decl.declarations.iter().any(|item| {
                item.init.as_ref().is_some_and(|expr| {
                    !matches!(item.id, BindingPattern::BindingIdentifier(_))
                        || !self.safe_read(expr, expr.span().start)
                })
            }),
            _ => super::extract_held_client_flow::may_throw(stmt),
        }
    }
}

pub(super) struct CallFinder<'a>(pub(super) &'a mut Vec<u32>);

/// Span of a branch that ends in a bare `return` outside any `try`.
pub(super) fn return_arm_span(arm: &Statement<'_>, guard: &Guard<'_>) -> Option<(u32, u32)> {
    let last = match arm {
        Statement::BlockStatement(block) => block.body.last(),
        other => Some(other),
    };
    let bare = matches!(last, Some(Statement::ReturnStatement(ret)) if ret.argument.is_none());
    (bare && !guard.in_try).then(|| (arm.span().start, arm.span().end))
}

impl<'a> Visit<'a> for CallFinder<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.0.push(call.span.start);
        walk::walk_call_expression(self, call);
    }
}
