use super::extract_binding_names::assignment_target_names;
use super::extract_held_client_hold::Hold;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BindingPattern,
    CallExpression, Expression, FormalParameters, Function, FunctionBody, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn undefined_expression(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expr),
        Expression::UnaryExpression(unary)
            if unary.operator == oxc_syntax::operator::UnaryOperator::Void
    )
}

pub(super) fn written_identifiers(expression: &Expression<'_>) -> Vec<String> {
    let mut visitor = WriteVisitor::default();
    visitor.visit_expression(expression);
    visitor.names
}

// A default initializer runs while later targets bind, so writes inside any
// default can change what another default reads. Collect writes from the
// initializer and the whole pattern conservatively, regardless of position
// or whether each default runs.
pub(super) fn bound_write_names(
    init: &Expression<'_>,
    pattern: &BindingPattern<'_>,
) -> Vec<String> {
    let mut visitor = WriteVisitor::default();
    visitor.visit_expression(init);
    visitor.visit_binding_pattern(pattern);
    visitor.names
}

pub(super) fn assigned_write_names(
    init: &Expression<'_>,
    target: &AssignmentTarget<'_>,
) -> Vec<String> {
    let mut visitor = WriteVisitor::default();
    visitor.visit_expression(init);
    visitor.visit_assignment_target(target);
    visitor.names
}

pub(super) fn identifier_written_before(writes: &[Vec<String>], expr: &Expression<'_>) -> bool {
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    writes
        .iter()
        .any(|writes| writes.iter().any(|name| name == id.name.as_str()))
}

#[derive(Default)]
struct WriteVisitor {
    names: Vec<String>,
    hoisted: Vec<String>,
}

impl<'a> Visit<'a> for WriteVisitor {
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        self.names.extend(assignment_target_names(&assignment.left));
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) =
            &update.argument
        {
            self.names.push(identifier.name.to_string());
        }
        walk::walk_update_expression(self, update);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        let (params, body, expression, name) = match unwrap_ts_wrappers(&call.callee) {
            Expression::FunctionExpression(function) => (
                &function.params,
                function.body.as_deref(),
                None,
                function.id.as_ref().map(|id| id.name.as_str()),
            ),
            Expression::ArrowFunctionExpression(arrow) => (
                &arrow.params,
                crate::ast::arrow_function_body(&arrow.body),
                arrow.body.as_expression(),
                None,
            ),
            _ => return,
        };
        self.iife_writes(call, params, body, expression, name);
    }

    fn visit_statement(&mut self, statement: &oxc_ast::ast::Statement<'a>) {
        let locals = match statement {
            oxc_ast::ast::Statement::BlockStatement(block) => {
                super::extract_held_client_flow::statement_locals(&block.body)
            }
            _ => super::extract_held_client_flow_control::loop_head::names(statement),
        };
        self.scoped(locals, |visitor| walk::walk_statement(visitor, statement));
    }

    fn visit_catch_clause(&mut self, clause: &oxc_ast::ast::CatchClause<'a>) {
        let names = clause
            .param
            .iter()
            .flat_map(|p| p.pattern.get_binding_identifiers())
            .map(|id| id.name.as_str())
            .collect();
        self.scoped(names, |visitor| walk::walk_catch_clause(visitor, clause));
    }

    fn visit_static_block(&mut self, block: &oxc_ast::ast::StaticBlock<'a>) {
        // Static blocks execute immediately but own their var declarations.
        let mut nested = Self::default();
        walk::walk_static_block(&mut nested, block);
        let locals = super::extract_held_client_flow::statement_locals(&block.body);
        self.names.extend(
            nested
                .names
                .into_iter()
                .filter(|name| !nested.hoisted.contains(name) && !locals.contains(&name.as_str())),
        );
    }

    fn visit_variable_declaration(&mut self, decl: &oxc_ast::ast::VariableDeclaration<'a>) {
        if decl.kind.is_var() {
            for item in &decl.declarations {
                self.hoisted.extend(super::binding_names(&item.id));
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}

// Literal projection already excludes reads after a write. Capture the
// earlier reads before detaching names and installing assignment targets.
pub(super) fn capture_operand_writes(
    active: &mut [Hold],
    expr: &Expression<'_>,
) -> Option<Vec<Hold>> {
    let nested = match expr {
        Expression::AssignmentExpression(assign) => &assign.right,
        other => other,
    };
    if let Expression::ArrayExpression(array) = unwrap_ts_wrappers(nested) {
        let mut captured = None;
        for item in &array.elements {
            use oxc_ast::ast::ArrayExpressionElement;
            let value = match item {
                ArrayExpressionElement::SpreadElement(spread) => &spread.argument,
                _ => match item.as_expression() {
                    Some(value) => value,
                    None => continue,
                },
            };
            let writes = written_identifiers(value);
            if !writes.is_empty() {
                captured.get_or_insert_with(|| active.to_vec());
                detach_writes(active, value, writes);
            }
        }
        return captured;
    }
    detach_writes(active, nested, written_identifiers(nested));
    None
}

// A direct copy from a still-live alias preserves that checkout. Check the
// source after earlier elements, never against the initial snapshot.
fn detach_writes(active: &mut [Hold], value: &Expression<'_>, writes: Vec<String>) {
    let source = match unwrap_ts_wrappers(value) {
        Expression::AssignmentExpression(assign)
            if assign.operator == oxc_ast::ast::AssignmentOperator::Assign
                && matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_)) =>
        {
            unwrap_ts_wrappers(&assign.right).get_identifier_reference()
        }
        _ => None,
    };
    for name in writes {
        for hold in active.iter_mut() {
            if !source.is_some_and(|id| hold.names.iter().any(|alias| alias == id.name.as_str())) {
                hold.names.retain(|alias| alias != &name);
            }
        }
    }
}

include!("extract_held_client_invoked.rs");
