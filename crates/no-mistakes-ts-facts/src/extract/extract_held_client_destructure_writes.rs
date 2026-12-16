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
        self.iife_writes(params, body, expression, name);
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
    let writes = written_identifiers(nested);
    let captured = (!writes.is_empty()
        && matches!(unwrap_ts_wrappers(nested), Expression::ArrayExpression(_)))
    .then(|| active.to_vec());
    for name in writes {
        for hold in active.iter_mut() {
            hold.names.retain(|alias| alias != &name);
        }
    }
    captured
}

impl WriteVisitor {
    // Call arguments have already run in the caller. Only writes from the
    // invoked body that escape its local bindings can change caller aliases.
    fn iife_writes<'a>(
        &mut self,
        params: &FormalParameters<'a>,
        body: Option<&FunctionBody<'a>>,
        expression: Option<&Expression<'a>>,
        name: Option<&str>,
    ) {
        let mut nested = Self::default();
        let mut locals = crate::fx::FxHashSet::default();
        locals.extend(name);
        for id in params
            .items
            .iter()
            .flat_map(|p| p.pattern.get_binding_identifiers())
            .chain(
                params
                    .rest
                    .iter()
                    .flat_map(|p| p.rest.argument.get_binding_identifiers()),
            )
        {
            locals.insert(id.name.as_str());
        }
        if let Some(body) = body {
            locals.extend(super::extract_held_client_flow::statement_locals(
                &body.statements,
            ));
            walk::walk_function_body(&mut nested, body);
        } else if let Some(expression) = expression {
            nested.visit_expression(expression);
        }
        self.names.extend(
            nested
                .names
                .into_iter()
                .filter(|name| !locals.contains(name.as_str())),
        );
    }
}
