//! A direct call can delegate dispatch before common processing.
//! Other callbacks may never run or may compare a different job.
use super::QueueVisitor;
use crate::extract_job_id::referenced_symbol;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, CallExpression, Expression, FunctionBody, Statement,
    VariableDeclarationKind,
};

pub(crate) fn delegated(
    visitor: &QueueVisitor<'_>,
    body: &FunctionBody<'_>,
) -> Option<(u32, bool)> {
    if visitor.active_processor.is_none()
        || visitor.active_processor != visitor.function_stack.last().copied()
    {
        return None;
    }
    let statements = body.statements.as_slice();
    // A direct call followed by unconditional work still runs. Keep the
    // outer fallback in that case, but do not count delegation itself as work.
    if let [prefix @ .., Statement::ReturnStatement(ret)] = statements {
        if matches!(prefix.last(), Some(Statement::ExpressionStatement(_)))
            && matches!(ret.argument.as_ref().map(Expression::get_inner_expression), Some(Expression::CallExpression(call)) if !call.optional)
        {
            if let Some(start) = invoked(visitor, prefix) {
                return Some((start, false));
            }
        }
    }
    invoked(visitor, statements).map(|start| (start, true))
}

fn invoked(visitor: &QueueVisitor<'_>, statements: &[Statement<'_>]) -> Option<u32> {
    let (last, declarations) = statements.split_last()?;
    let expr = match last {
        Statement::ReturnStatement(ret) => ret.argument.as_ref()?,
        Statement::ExpressionStatement(stmt) => &stmt.expression,
        _ => return None,
    };
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return None;
    };
    if call.optional {
        return None;
    }
    let callee = call.callee.get_inner_expression();
    match declarations {
        [] if !call.arguments.is_empty() => for_each(call),
        [] => closure(callee),
        [decl] if call.arguments.is_empty() => {
            let Expression::Identifier(id) = callee else {
                return None;
            };
            let symbol = referenced_symbol(visitor, id)?;
            match decl {
                Statement::FunctionDeclaration(func)
                    if func.id.as_ref()?.symbol_id.get() == Some(symbol)
                        && !func.generator
                        && func.params.parameters_count() == 0 =>
                {
                    Some(func.span.start)
                }
                Statement::VariableDeclaration(vars)
                    if vars.kind == VariableDeclarationKind::Const =>
                {
                    let [var] = vars.declarations.as_slice() else {
                        return None;
                    };
                    let BindingPattern::BindingIdentifier(binding) = &var.id else {
                        return None;
                    };
                    if binding.symbol_id.get() != Some(symbol) {
                        return None;
                    }
                    closure(var.init.as_ref()?.get_inner_expression())
                }
                _ => None,
            }
        }
        _ => None,
    }
}

// An array literal with a concrete element invokes forEach at least once.
// Holes, spreads and arbitrary receivers give no such guarantee.
fn for_each(call: &CallExpression<'_>) -> Option<u32> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let Expression::ArrayExpression(array) = member.object.get_inner_expression() else {
        return None;
    };
    if member.property.name != "forEach"
        || !array.elements.iter().any(|item| {
            !matches!(
                item,
                ArrayExpressionElement::SpreadElement(_) | ArrayExpressionElement::Elision(_)
            )
        })
    {
        return None;
    }
    closure(
        call.arguments
            .first()?
            .as_expression()?
            .get_inner_expression(),
    )
}

fn closure(expr: &Expression<'_>) -> Option<u32> {
    match expr {
        Expression::ArrowFunctionExpression(arrow) if arrow.params.parameters_count() == 0 => {
            Some(arrow.span.start)
        }
        Expression::FunctionExpression(func)
            if !func.generator && func.params.parameters_count() == 0 =>
        {
            Some(func.span.start)
        }
        _ => None,
    }
}

pub(super) fn unproven(visitor: &QueueVisitor<'_>) -> bool {
    let current = visitor.function_stack.last().copied();
    visitor.active_processor.is_some()
        && visitor.active_processor != current
        && visitor.processor_consts.delegated != current
}
