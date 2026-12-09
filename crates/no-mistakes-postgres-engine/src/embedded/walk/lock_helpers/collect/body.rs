use super::super::{option_query, parameters, query, summary::Query};
use super::{Candidate, LockHelpers};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Statement, VariableDeclarationKind};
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
                let scalar_locals = FxHashSet::default();
                calls.extend(self.expression(
                    expression,
                    true,
                    &params,
                    helpers,
                    &scalar_locals,
                )?);
            }
            Body::Block(statements) => {
                let mut returned = false;
                let mut scalar_locals = FxHashSet::default();
                let mut initialized_scalar_locals = FxHashSet::default();
                for statement in statements {
                    if let Some(names) = scalar_declaration_names(statement) {
                        scalar_locals.extend(names);
                    }
                }
                for statement in statements {
                    if let Some(names) = scalar_declaration_names(statement) {
                        initialized_scalar_locals.extend(names);
                        continue;
                    }
                    let (expression, is_return) = match statement {
                        Statement::ExpressionStatement(statement) => {
                            (Some(&statement.expression), false)
                        }
                        Statement::ReturnStatement(statement) => {
                            if statement.argument.as_ref().is_some_and(|expression| {
                                matches!(
                                    unwrap_ts_wrappers(expression),
                                    Expression::Identifier(id)
                                        if initialized_scalar_locals.contains(id.name.as_str())
                                )
                            }) {
                                returned = true;
                                continue;
                            }
                            (statement.argument.as_ref(), true)
                        }
                        Statement::EmptyStatement(_) => continue,
                        Statement::ThrowStatement(_) if returned => continue,
                        _ => return None,
                    };
                    if !returned {
                        if let Some(expression) = expression {
                            calls.extend(self.expression(
                                expression,
                                is_return,
                                &params,
                                helpers,
                                &scalar_locals,
                            )?);
                        }
                        returned = is_return;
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
        scalar_locals: &FxHashSet<String>,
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
            if scalar_locals.contains(name) {
                return None;
            }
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
            scalar_locals,
        )
        .or_else(|| query::summarize(call, params, self.source).map(|query| vec![query]))
    }
}

fn scalar_declaration_names(statement: &Statement<'_>) -> Option<Vec<String>> {
    let Statement::VariableDeclaration(declaration) = statement else {
        return None;
    };
    if declaration.kind != VariableDeclarationKind::Const || declaration.declarations.is_empty() {
        return None;
    }
    declaration
        .declarations
        .iter()
        .map(|declarator| {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                return None;
            };
            declarator
                .init
                .as_ref()
                .filter(|init| unwrap_ts_wrappers(init).is_literal())
                .map(|_| id.name.to_string())
        })
        .collect()
}
