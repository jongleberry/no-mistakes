//! Call-expression and forwarding-function extraction helpers for wrapper summaries.

use super::{FileSummary, ForwardProgram, ForwardSpec, LocalExpr};
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, CallExpression, Expression, FormalParameter, Function,
    Statement,
};

pub(in super::super) fn expr_to_local(expr: &Expression<'_>, summary: &mut FileSummary) -> Option<LocalExpr> {
    let expr = unwrap_expr(expr);
    match expr {
        Expression::Identifier(id) => Some(LocalExpr::Ident(id.name.to_string())),
        Expression::StaticMemberExpression(m) => Some(LocalExpr::Member(
            Box::new(expr_to_local(&m.object, summary)?),
            m.property.name.to_string(),
        )),
        Expression::ComputedMemberExpression(m) => Some(LocalExpr::Member(
            Box::new(expr_to_local(&m.object, summary)?),
            static_str(&m.expression)?,
        )),
        Expression::CallExpression(call) => {
            if let Some(src) = require_source(call) {
                return Some(LocalExpr::Namespace(src));
            }
            if call.arguments.len() == 1 {
                let wrapper = expr_to_local(&call.callee, summary)?;
                let inner = expr_to_local(call.arguments[0].as_expression()?, summary)?;
                return Some(LocalExpr::PromisifyCall {
                    wrapper: Box::new(wrapper),
                    inner: Box::new(inner),
                });
            }
            None
        }
        Expression::ArrowFunctionExpression(arrow) => {
            let call = arrow.body.as_expression().and_then(|e| match unwrap_expr(e) {
                Expression::CallExpression(c) => Some(c.as_ref()),
                _ => None,
            })?;
            let fwd = forward_from_call(&arrow.params.items, call, summary)?;
            summary.forwarded_body_offsets.insert(fwd.body_call_offset);
            Some(LocalExpr::Forward(fwd))
        }
        Expression::FunctionExpression(func) => {
            let fwd = extract_forward_fn(func)?;
            summary.forwarded_body_offsets.insert(fwd.body_call_offset);
            Some(LocalExpr::Forward(fwd))
        }
        _ => None,
    }
}

pub(super) fn extract_forward_fn(func: &Function<'_>) -> Option<ForwardSpec> {
    let stmts = &func.body.as_ref()?.statements;
    let ret = stmts.iter().find_map(|s| match s {
        Statement::ReturnStatement(r) => r.argument.as_ref(),
        _ => None,
    })?;
    let Expression::CallExpression(call) = unwrap_expr(ret) else {
        return None;
    };
    let mut dummy = FileSummary::default();
    forward_from_call(&func.params.items, call, &mut dummy)
}

fn forward_from_call(
    params: &[FormalParameter<'_>],
    call: &CallExpression<'_>,
    summary: &mut FileSummary,
) -> Option<ForwardSpec> {
    let names: Vec<Option<&str>> = params
        .iter()
        .map(|p| match &p.pattern {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
            _ => None,
        })
        .collect();
    let callee = expr_to_local(&call.callee, summary)?;
    let arg0 = call.arguments.first()?.as_expression()?;
    let (program_arg, argv_expr) = if let Some(s) = static_str(arg0) {
        if s != "gh" {
            return None;
        }
        (ForwardProgram::FixedGh, call.arguments.get(1)?.as_expression()?)
    } else if let Expression::Identifier(id) = unwrap_expr(arg0) {
        let p_idx = names.iter().position(|n| *n == Some(id.name.as_str()))?;
        match call.arguments.get(1).and_then(|a| a.as_expression()) {
            Some(second) => (ForwardProgram::Param(p_idx), second),
            None => (ForwardProgram::FixedGh, arg0),
        }
    } else {
        return None;
    };
    let (argv_param_index, prepends_api) = match unwrap_expr(argv_expr) {
        Expression::Identifier(id) => (names.iter().position(|n| *n == Some(id.name.as_str()))?, false),
        Expression::ArrayExpression(arr) if arr.elements.len() == 2 => {
            let first = static_str(arr.elements[0].as_expression()?)?;
            let ArrayExpressionElement::SpreadElement(spread) = &arr.elements[1] else {
                return None;
            };
            let Expression::Identifier(id) = unwrap_expr(&spread.argument) else {
                return None;
            };
            if first != "api" {
                return None;
            }
            (names.iter().position(|n| *n == Some(id.name.as_str()))?, true)
        }
        _ => return None,
    };
    Some(ForwardSpec {
        callee: Box::new(callee),
        body_call_offset: call.span.start,
        program_arg,
        argv_param_index,
        prepends_api,
    })
}

fn require_source(call: &CallExpression<'_>) -> Option<String> {
    matches!(&call.callee, Expression::Identifier(id) if id.name == "require")
        .then(|| call.arguments.first()?.as_expression().and_then(static_str))
        .flatten()
}

pub(in super::super) fn unwrap_expr<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        expr = match expr {
            Expression::ParenthesizedExpression(p) => &p.expression,
            Expression::TSAsExpression(t) => &t.expression,
            Expression::TSSatisfiesExpression(t) => &t.expression,
            Expression::TSNonNullExpression(t) => &t.expression,
            Expression::TSTypeAssertion(t) => &t.expression,
            Expression::TSInstantiationExpression(t) => &t.expression,
            Expression::AwaitExpression(a) => &a.argument,
            Expression::SequenceExpression(s) => match s.expressions.last() {
                Some(last) => last,
                None => return expr,
            },
            _ => return expr,
        };
    }
}

pub(in super::super) fn static_str(expr: &Expression<'_>) -> Option<String> {
    match unwrap_expr(expr) {
        Expression::StringLiteral(s) => s.value.as_str().map(str::to_owned),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t.quasis.first().map(|q| {
            q.value
                .cooked
                .as_ref()
                .and_then(|s| s.as_str())
                .unwrap_or(q.value.raw.as_str())
                .to_owned()
        }),
        _ => None,
    }
}
