mod branches;
mod response;

use super::control_flow::name;
use super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BlockStatement, CallExpression,
    DoWhileStatement, Expression, ForInStatement, ForOfStatement, ForStatement, Function,
    IfStatement, ObjectPropertyKind, Program, ReturnStatement, StaticMemberExpression,
    SwitchStatement, TryStatement, UnaryExpression, VariableDeclaration, VariableDeclarator,
    WhileStatement,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn index(program: &Program<'_>) -> FlowIndex {
    let mut flow = FlowIndex::default();
    flow.push();
    flow.visit_program(program);
    flow
}

impl<'a> Visit<'a> for FlowIndex {
    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.response_scope(&func.params, |flow| walk::walk_function(flow, func, flags));
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.response_scope(&arrow.params, |flow| {
            walk::walk_arrow_function_expression(flow, arrow)
        });
    }

    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        let outer = self.current.take();
        walk::walk_function_body(self, body);
        self.current = outer;
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.push();
        let exits = block
            .body
            .last()
            .is_some_and(|last| super::bounds::exits(last, self.switch_loop != self.current));
        self.with_exit(exits, |flow| walk::walk_block_statement(flow, block));
        self.pop();
    }

    fn visit_continue_statement(&mut self, stmt: &oxc_ast::ast::ContinueStatement<'a>) {
        self.carry_pending(stmt.label.as_ref().map(|id| id.name.as_str()));
    }

    fn visit_labeled_statement(&mut self, stmt: &oxc_ast::ast::LabeledStatement<'a>) {
        use oxc_span::GetSpan;
        self.labels
            .push((stmt.label.name.to_string(), stmt.body.span().start as usize));
        walk::walk_labeled_statement(self, stmt);
        self.labels.pop();
    }

    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        let outer = self.switch_loop;
        self.switch_loop = self.current;
        walk::walk_switch_statement(self, stmt);
        self.switch_loop = outer;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        walk::walk_variable_declarator(self, decl);
        self.declare_response(decl);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        walk::walk_variable_declaration(self, decl);
        self.remember_properties(decl);
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if !self.replace_field(expr) {
            walk::walk_assignment_expression(self, expr);
        }
        self.assign_response(expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if !expr.operator.is_delete() || !self.delete_field(&expr.argument) {
            walk::walk_unary_expression(self, expr);
        }
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        self.read_field(member);
        walk::walk_static_member_expression(self, member);
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        self.return_response(stmt);
        walk::walk_return_statement(self, stmt);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(Expression::Identifier(id)) =
            call.arguments.first().and_then(|arg| arg.as_expression())
        {
            if let Some(cursor) = self
                .response(id.name.as_str())
                .and_then(|response| response.cursor.clone())
            {
                self.calls
                    .entry(call.span.start as usize)
                    .or_default()
                    .cursor = Some(cursor);
            }
        }
        if let Some(input) = super::control_flow::command_input(call) {
            for prop in &input.properties {
                let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                    continue;
                };
                let key = call.span.start as usize;
                match prop_key_name(&prop.key).as_deref() {
                    Some("RequestItems") => {
                        let response = self.calls.entry(key).or_default();
                        response.requests = vec![name(&prop.value).map(|id| (id, None))];
                        response.fixed_request =
                            matches!(unwrap_ast(&prop.value), Expression::ObjectExpression(_));
                    }
                    Some("ExclusiveStartKey") => {
                        self.calls.entry(key).or_default().cursor = name(&prop.value)
                    }
                    _ => {}
                }
            }
        }
        if let Some(scope) = self.active() {
            let callee = match &call.callee {
                Expression::Identifier(id) => id.name.as_str(),
                Expression::StaticMemberExpression(m) => m.property.name.as_str(),
                _ => "",
            };
            scope.backoff |= matches!(
                callee,
                "sleep" | "delay" | "setTimeout" | "backoff" | "jitter"
            );
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_try_statement(&mut self, stmt: &TryStatement<'a>) {
        if let Some(scope) = self.active() {
            scope.retry |= stmt.handler.is_some();
        }
        walk::walk_try_statement(self, stmt);
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        let loop_break = self.switch_loop != self.current;
        if let Some(scope) = self.active() {
            scope.bounded |= super::bounds::exits(&stmt.consequent, loop_break)
                && super::bounds::cap(&stmt.test, true);
        }
        self.visit_expression(&stmt.test);
        self.visit_branches(stmt);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        let outer = self.start_loop(stmt.span, stmt.test.as_ref(), stmt.update.as_ref());
        walk::walk_for_statement(self, stmt);
        self.current = outer;
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        let outer = self.start_loop(stmt.span, None, None);
        walk::walk_for_in_statement(self, stmt);
        self.current = outer;
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        let outer = self.start_loop(stmt.span, None, None);
        walk::walk_for_of_statement(self, stmt);
        self.current = outer;
    }

    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        let outer = self.start_loop(stmt.span, Some(&stmt.test), None);
        walk::walk_while_statement(self, stmt);
        self.current = outer;
    }

    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        let outer = self.start_loop(stmt.span, Some(&stmt.test), None);
        walk::walk_do_while_statement(self, stmt);
        self.current = outer;
    }
}
