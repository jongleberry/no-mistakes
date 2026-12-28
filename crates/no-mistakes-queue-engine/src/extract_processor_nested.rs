//! A sole call to a parameterless closure delegates the processor body.
//! Other callbacks may never run or may compare a different job.
use super::QueueVisitor;
use crate::extract_job_id::referenced_symbol;
use oxc_ast::ast::{BindingPattern, Expression, FunctionBody, Statement, VariableDeclarationKind};

pub(crate) fn delegated(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> Option<u32> {
    if visitor.active_processor.is_none()
        || visitor.active_processor != visitor.function_stack.last().copied()
    {
        return None;
    }
    let (last, declarations) = body.statements.split_last()?;
    let expr = match last {
        Statement::ReturnStatement(ret) => ret.argument.as_ref()?,
        Statement::ExpressionStatement(stmt) => &stmt.expression,
        _ => return None,
    };
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return None;
    };
    if call.optional || !call.arguments.is_empty() {
        return None;
    }
    let callee = call.callee.get_inner_expression();
    match declarations {
        [] => closure(callee),
        [decl] => {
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
