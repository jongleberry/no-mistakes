use super::super::{option_query, parameters, query, summary::Query};
use super::{Candidate, LockHelpers};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Statement};
use std::collections::HashSet;

pub(super) enum Body<'a> {
    Block(&'a [Statement<'a>]),
    Expression(&'a Expression<'a>),
}

pub(super) struct Context<'a> {
    pub source: &'a str,
    pub bindings: &'a HashSet<String>,
    pub options: &'a crate::EmbeddedSqlOptions,
    pub functions: &'a super::super::super::resolve::LocalFunctions,
}

impl Context<'_> {
    pub(super) fn summarize(
        &self,
        candidate: &Candidate<'_>,
        helpers: &LockHelpers,
    ) -> Option<Vec<Query>> {
        if candidate.params.rest.is_some() {
            return None;
        }
        let params = candidate
            .params
            .items
            .iter()
            .map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(id) if param.initializer.is_none() => {
                    Some(id.name.as_str())
                }
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        let mut calls = Vec::new();
        match candidate.body {
            Body::Expression(expression) => {
                calls.extend(self.expression(expression, true, &params, helpers)?);
            }
            Body::Block(statements) => {
                for statement in statements {
                    match statement {
                        Statement::ExpressionStatement(statement) => {
                            calls.extend(self.expression(
                                &statement.expression,
                                false,
                                &params,
                                helpers,
                            )?);
                        }
                        Statement::ReturnStatement(statement) => {
                            if let Some(argument) = &statement.argument {
                                calls.extend(self.expression(argument, true, &params, helpers)?);
                            }
                            break;
                        }
                        Statement::EmptyStatement(_) => {}
                        _ => return None,
                    }
                    if calls.len() > 256 {
                        return None;
                    }
                }
            }
        }
        (calls.len() <= 256).then_some(calls)
    }

    fn expression(
        &self,
        expression: &Expression<'_>,
        returned: bool,
        params: &[&str],
        helpers: &LockHelpers,
    ) -> Option<Vec<Query>> {
        let expression = unwrap_ts_wrappers(expression);
        let expression = match expression {
            Expression::AwaitExpression(awaited) => unwrap_ts_wrappers(&awaited.argument),
            expression if returned => expression,
            _ => return None,
        };
        if expression.is_literal() {
            return Some(Vec::new());
        }
        let Expression::CallExpression(call) = expression else {
            return None;
        };
        if call.optional
            || call
                .arguments
                .iter()
                .any(|arg| arg.as_expression().is_none())
        {
            return None;
        }
        if let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) {
            let name = id.name.as_str();
            if !params.contains(&name) && !self.bindings.contains(name) {
                return parameters::compose(helpers.get(name)?, call, params);
            }
        }
        option_query::summarize(
            call,
            params,
            self.source,
            self.bindings,
            self.options,
            self.functions,
        )
        .or_else(|| query::summarize(call, params, self.source).map(|query| vec![query]))
    }
}
