use super::extract_held_client_flow_control::loop_body;
use super::extract_held_client_release::release_statement_name;
use super::ImportCollector;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Statement};
use oxc_ast_visit::{walk, Visit};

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

pub(super) struct Guard<'a> {
    pub(super) name: &'a str,
    pub(super) collector: &'a ImportCollector,
}

impl Guard<'_> {
    fn safe_read(&self, expr: &Expression<'_>) -> bool {
        let expr = unwrap_ts_wrappers(expr);
        if let Expression::Identifier(id) = expr {
            let name = id.name.as_str();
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
            Statement::IfStatement(branch) => !self.safe_read(&branch.test),
            Statement::VariableDeclaration(decl) => decl.declarations.iter().any(|item| {
                item.init.as_ref().is_some_and(|expr| {
                    !matches!(item.id, BindingPattern::BindingIdentifier(_))
                        || !self.safe_read(expr)
                })
            }),
            _ => super::extract_held_client_flow::may_throw(stmt),
        }
    }
}

pub(super) struct CallFinder<'a>(pub(super) &'a mut Vec<u32>);

impl<'a> Visit<'a> for CallFinder<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.0.push(call.span.start);
        walk::walk_call_expression(self, call);
    }
}
