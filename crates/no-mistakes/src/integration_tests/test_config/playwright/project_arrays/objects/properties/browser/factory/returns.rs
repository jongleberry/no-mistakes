use super::super::shared;
use super::Ctx;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, Function, FunctionBody,
    ReturnStatement, Statement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

pub(super) enum State {
    Inline,
    Path(String),
    UncertainPath(String),
    Unknown,
}

pub(super) fn mark_uncertain(states: Vec<State>) -> Vec<State> {
    states
        .into_iter()
        .map(|state| match state {
            State::Path(path) => State::UncertainPath(path),
            other => other,
        })
        .collect()
}

fn returned(value: &Expression<'_>, source: &str) -> State {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
        return State::Unknown;
    };
    // Only trust literal values here. A function-local name may shadow
    // a module binding and cannot be resolved in the caller's scope.
    let lookup = shared::property_lookup_literal_deep(
        object,
        "storageState",
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let shared::PropertyLookup::Value(value) = lookup else {
        return State::Unknown;
    };
    let value = unwrap_ts_wrappers(value);
    if matches!(value, Expression::ObjectExpression(_)) {
        State::Inline
    } else {
        shared::optional_string(value, source).map_or(State::Unknown, State::Path)
    }
}

struct Returns<'s> {
    source: &'s str,
    states: Vec<State>,
}

impl<'a> Visit<'a> for Returns<'_> {
    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        self.states.push(
            statement
                .argument
                .as_ref()
                .map_or(State::Unknown, |v| returned(v, self.source)),
        );
    }
    // A callback's returns belong to a different call.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}

fn always_returns(statements: &[Statement<'_>]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => always_returns(&block.body),
        Statement::IfStatement(stmt) => {
            always_returns(std::slice::from_ref(&stmt.consequent))
                && stmt
                    .alternate
                    .as_ref()
                    .is_some_and(|alt| always_returns(std::slice::from_ref(alt)))
        }
        _ => false,
    })
}

pub(super) fn body(body: &FunctionBody<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    let mut returns = Returns {
        source: ctx.source,
        states: Vec::new(),
    };
    returns.visit_function_body(body);
    if !always_returns(&body.statements) {
        returns.states.push(State::Unknown);
    }
    Ok(if ctx.functions.is_non_sync(body) {
        mark_uncertain(returns.states)
    } else {
        returns.states
    })
}

pub(super) fn arrow(f: &ArrowFunctionExpression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    let states = match &f.body {
        ArrowFunctionBody::FunctionBody(block) => body(block, ctx)?,
        expr => vec![returned(expr.to_expression(), ctx.source)],
    };
    Ok(if f.r#async {
        mark_uncertain(states)
    } else {
        states
    })
}
