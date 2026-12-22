use super::extract_held_client_destructure::{
    assignment_projections, unknown_assignment_projections,
};
use crate::fx::FxHashMap;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, SimpleAssignmentTarget, Statement};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::AssignmentOperator;

pub(super) fn release_statement_name<'a>(stmt: &'a Statement<'a>) -> Option<&'a str> {
    release_statement(stmt).map(|(name, _)| name)
}

pub(super) fn release_statement<'a>(stmt: &'a Statement<'a>) -> Option<(&'a str, bool)> {
    let Statement::ExpressionStatement(expr_stmt) = stmt else {
        return None;
    };
    release_expression(&expr_stmt.expression)
}

// The closing parenthesis separates argument evaluation (still held)
// from suspension of an enclosing await or yield (already released).
pub(super) fn release_point<'a>(
    stmt: &'a Statement<'a>,
) -> Option<(&'a str, &'a CallExpression<'a>)> {
    let Statement::ExpressionStatement(stmt) = stmt else {
        return None;
    };
    let expr = match unwrap_ts_wrappers(&stmt.expression) {
        Expression::YieldExpression(y) => y.argument.as_ref()?,
        other => other,
    };
    invocation(expr)
}

pub(super) fn release_expression<'a>(expr: &'a Expression<'a>) -> Option<(&'a str, bool)> {
    release_call(expr).map(|(name, throws, _)| (name, throws))
}

pub(super) fn release_call<'a>(expr: &'a Expression<'a>) -> Option<(&'a str, bool, u32)> {
    let (name, call) = invocation(expr)?;
    let may_throw = call.arguments.iter().any(|arg| {
        arg.as_expression()
            .is_none_or(|expr| !unwrap_ts_wrappers(expr).is_literal())
    });
    Some((name, may_throw, call.span.end - 1))
}

fn invocation<'a>(expr: &'a Expression<'a>) -> Option<(&'a str, &'a CallExpression<'a>)> {
    let expr = match unwrap_ts_wrappers(expr) {
        Expression::AwaitExpression(await_expr) => unwrap_ts_wrappers(&await_expr.argument),
        other => other,
    };
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    Some((call_release_name(call)?, call))
}

impl super::extract_held_client_flow::Flow<'_> {
    pub(super) fn apply_release_expression(
        &mut self,
        active: &mut Vec<super::extract_held_client_hold::Hold>,
        expr: &Expression<'_>,
    ) -> bool {
        if let Some((name, _, end)) = release_call(expr) {
            super::extract_held_client_hold::close_name(active, name, end, self.owner, self.out);
            return true;
        }
        self.apply_factory_end_expr(active, expr)
    }

    pub(super) fn apply_assignment(
        &mut self,
        active: &mut Vec<super::extract_held_client_hold::Hold>,
        expr: &Expression<'_>,
        end: u32,
        captured: Option<&[super::extract_held_client_hold::Hold]>,
    ) {
        let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(expr) else {
            return;
        };
        let projections = if assign.operator == AssignmentOperator::Assign {
            assignment_projections(&assign.left, &assign.right)
        } else {
            unknown_assignment_projections(&assign.left)
        };
        self.bind_projections(active, projections, end, captured, false);
    }
}

pub(super) fn call_release_name<'a>(call: &'a CallExpression<'a>) -> Option<&'a str> {
    if call.optional {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || member.property.name != "release" {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    Some(id.name.as_str())
}

type Release<'a> = (&'a str, bool, &'a Expression<'a>);

pub(super) struct ReleaseHelpers<'a>(FxHashMap<&'a str, Release<'a>>);

impl<'a> ReleaseHelpers<'a> {
    pub(super) fn new(statements: &'a [Statement<'a>]) -> Self {
        let mut helpers = Self(statements.iter().filter_map(release_helper).collect());
        if !helpers.0.is_empty() {
            for stmt in statements {
                helpers.visit_statement(stmt);
            }
        }
        helpers
    }

    pub(super) fn released_client(&self, stmt: &Statement<'_>) -> Option<Release<'a>> {
        let Statement::ExpressionStatement(stmt) = stmt else {
            return None;
        };
        let Expression::AwaitExpression(awaited) = unwrap_ts_wrappers(&stmt.expression) else {
            return None;
        };
        let Expression::CallExpression(call) = unwrap_ts_wrappers(&awaited.argument) else {
            return None;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if call.optional || !call.arguments.is_empty() {
            return None;
        }
        self.0.get(id.name.as_str()).copied()
    }
}

impl<'a> Visit<'a> for ReleaseHelpers<'a> {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.0.remove(id.name.as_str());
        }
        oxc_ast_visit::walk::walk_simple_assignment_target(self, target);
    }
}

fn release_helper<'a>(stmt: &'a Statement<'a>) -> Option<(&'a str, Release<'a>)> {
    let Statement::FunctionDeclaration(function) = stmt else {
        return None;
    };
    if function.generator || !function.params.items.is_empty() || function.params.rest.is_some() {
        return None;
    }
    let [stmt] = function.body.as_ref()?.statements.as_slice() else {
        return None;
    };
    let name = function.id.as_ref()?.name.as_str();
    let Statement::ExpressionStatement(body) = stmt else {
        return None;
    };
    let (client, may_throw) = release_expression(&body.expression)?;
    Some((name, (client, may_throw, &body.expression)))
}

// A direct call followed immediately by release leaves no intervening await.
// Destructured bindings can run arbitrary defaults after the call returns.
pub(super) fn call_before_release(statements: &[Statement<'_>], name: &str) -> Option<u32> {
    statements.iter().enumerate().find_map(|(i, stmt)| {
        let immediate = |next| release_statement(next) == Some((name, false));
        let init = match stmt {
            // Returning a value runs finally without awaiting the returned tasks.
            Statement::TryStatement(block)
                if immediate(block.finalizer.as_ref()?.body.first()?) =>
            {
                let Statement::ReturnStatement(ret) = block.block.body.last()? else {
                    return None;
                };
                ret.argument.as_ref()?
            }
            _ if !immediate(statements.get(i + 1)?) => return None,
            Statement::ExpressionStatement(stmt) => &stmt.expression,
            Statement::VariableDeclaration(decl) if decl.declarations.len() == 1 => {
                let item = &decl.declarations[0];
                item.id.get_binding_identifier()?;
                item.init.as_ref()?
            }
            _ => return None,
        };
        let Expression::CallExpression(call) = unwrap_ts_wrappers(init) else {
            return None;
        };
        Some(call.span.start)
    })
}
