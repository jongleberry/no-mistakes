//! Functions a callback may call: plain parameters and one returned expression
//! that reads only them. Such a call writes nothing and cannot recurse.
use super::eval::{child_env, eval, Env, Eval};
use crate::fx::FxHashMap;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BinaryOperator, CallExpression, Expression,
    FormalParameters, FunctionBody, Statement, UnaryOperator,
};

pub type Functions<'a> = FxHashMap<&'a str, Function<'a>>;

pub struct Function<'a> {
    params: Vec<&'a str>,
    body: &'a Expression<'a>,
}

impl<'a> Function<'a> {
    pub fn declared(function: &'a oxc_ast::ast::Function<'a>) -> Option<Self> {
        if function.r#async || function.generator {
            return None;
        }
        Self::read(&function.params, returned(function.body.as_deref()?)?)
    }

    pub fn arrow(arrow: &'a ArrowFunctionExpression<'a>) -> Option<Self> {
        if arrow.r#async {
            return None;
        }
        let body = match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => returned(body)?,
            body => body.as_expression()?,
        };
        Self::read(&arrow.params, body)
    }

    fn read(params: &'a FormalParameters<'a>, body: &'a Expression<'a>) -> Option<Self> {
        if params.rest.is_some() {
            return None;
        }
        let params = params
            .items
            .iter()
            .map(|param| match param.initializer {
                Some(_) => None,
                None => param.pattern.get_binding_identifier(),
            })
            .map(|id| id.map(|id| id.name.as_str()))
            .collect::<Option<Vec<_>>>()?;
        reads_only(body, &params).then_some(Self { params, body })
    }

    fn call(&self, call: &CallExpression<'_>, env: &Env<'_, '_>) -> Eval {
        if call.arguments.len() != self.params.len() {
            return Err("it calls a function with other arguments than it declares".into());
        }
        let mut bound = Vec::new();
        for (name, argument) in self.params.iter().zip(&call.arguments) {
            let argument = argument.as_expression().ok_or("it spreads an argument")?;
            bound.push(((*name).to_string(), eval(argument, env)?));
        }
        eval(self.body, &child_env(None, bound, env.ctx))
    }
}

/// `format(name)`, when `format` is one of the context's functions.
pub(super) fn call(call: &CallExpression<'_>, env: &Env<'_, '_>) -> Option<Eval> {
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let function = env.ctx.functions?.get(callee.name.as_str())?;
    Some(function.call(call, env))
}

fn returned<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(statement)] => statement.argument.as_ref(),
        _ => None,
    }
}

/// Lists the accepted forms, so an unknown one is never taken for a plain read.
fn reads_only(expr: &Expression<'_>, params: &[&str]) -> bool {
    let all = |parts: &[&Expression<'_>]| parts.iter().all(|part| reads_only(part, params));
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => params.contains(&id.name.as_str()),
        Expression::StaticMemberExpression(member) => all(&[&member.object]),
        Expression::TemplateLiteral(template) => template
            .expressions
            .iter()
            .all(|part| reads_only(part, params)),
        Expression::ConditionalExpression(c) => all(&[&c.test, &c.consequent, &c.alternate]),
        Expression::LogicalExpression(l) => all(&[&l.left, &l.right]),
        Expression::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::StrictEquality
                    | BinaryOperator::StrictInequality
                    | BinaryOperator::Addition
            ) && all(&[&b.left, &b.right])
        }
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::LogicalNot && all(&[&u.argument])
        }
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "functions_tests.rs"]
mod tests;
