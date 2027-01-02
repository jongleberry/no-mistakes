//! A single discarded helper call over a literal tuple has a known sequence
//! of effects. Keep the normal call walk, but splice one site per iteration.
use super::{site_hole, RecoveredSql, ScopeVisitor};
use crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ForOfStatement, ForStatementLeft,
    Statement,
};
use oxc_ast_visit::walk;

pub(in crate::embedded::walk) struct FixedLoop {
    pub start: u32,
    pub receiver: String,
    pub hole: RecoveredSql,
}

pub(in crate::embedded::walk) fn walk_body<'a>(
    visitor: &mut ScopeVisitor<'a>,
    statement: &ForOfStatement<'a>,
) {
    if let Some(plan) = recover(visitor, statement) {
        // Keep the exact append sequence, but mark the call's own transaction
        // effects as repeated without joining the builder with its prior state.
        let enclosing = visitor.execution_loop;
        visitor.execution_loop = enclosing.or(Some(statement.span.start));
        visitor.fixed_loop = Some(plan);
        walk::walk_for_of_statement(visitor, statement);
        visitor.fixed_loop = None;
        visitor.execution_loop = enclosing;
    } else {
        visitor.with_append_loop(statement.span.start, |visitor| {
            walk::walk_for_of_statement(visitor, statement);
        });
    }
}

fn recover(visitor: &ScopeVisitor<'_>, stmt: &ForOfStatement<'_>) -> Option<FixedLoop> {
    if visitor.head_calls_only
        || stmt.r#await
        || visitor.loop_depth != 0
        || visitor.control_depth != 0
    {
        return None;
    }
    let ForStatementLeft::VariableDeclaration(decl) = &stmt.left else {
        return None;
    };
    let item = decl.declarations.first()?;
    let BindingPattern::BindingIdentifier(binding) = &item.id else {
        return None;
    };
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(&stmt.right) else {
        return None;
    };
    if !decl.kind.is_const() || !(1..=MAX_EMBEDDED_SQL_VARIANTS).contains(&array.elements.len()) {
        return None;
    }
    let call = only_call(&stmt.body)?;
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    // Nested calls and mutable arguments can change between iterations.
    if !call.arguments.iter().all(|arg| {
        matches!(
            arg,
            Argument::Identifier(_)
                | Argument::StringLiteral(_)
                | Argument::NullLiteral(_)
                | Argument::BooleanLiteral(_)
        )
    }) {
        return None;
    }
    let (receiver, args) = super::builder_args(visitor, call, callee.name.as_str())?;
    if visitor.append_crosses_function(&receiver) {
        return None;
    }
    let mut holes = Vec::with_capacity(array.elements.len());
    for element in &array.elements {
        let value = element.as_expression()?;
        if !matches!(
            value,
            Expression::StringLiteral(_)
                | Expression::NumericLiteral(_)
                | Expression::BooleanLiteral(_)
                | Expression::NullLiteral(_)
        ) {
            return None;
        }
        let mut row = args.clone();
        for (arg, slot) in call.arguments.iter().zip(&mut row) {
            if matches!(arg, Argument::Identifier(id) if id.name == binding.name) {
                *slot = super::args::value(visitor, value, false)?;
            }
        }
        holes.push(site_hole(visitor, call, callee.name.as_str(), row, false));
    }
    let mut parts = holes.into_iter();
    let mut hole = parts.next()?;
    for part in parts {
        hole.append(part);
    }
    Some(FixedLoop {
        start: call.span.start,
        receiver,
        hole,
    })
}

fn only_call<'a>(body: &'a Statement<'a>) -> Option<&'a CallExpression<'a>> {
    let body = match body {
        Statement::BlockStatement(block) => {
            let [only] = block.body.as_slice() else {
                return None;
            };
            only
        }
        other => other,
    };
    let Statement::ExpressionStatement(statement) = body else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&statement.expression) else {
        return None;
    };
    Some(call)
}
