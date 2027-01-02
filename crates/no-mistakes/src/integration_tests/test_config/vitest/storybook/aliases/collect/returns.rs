use super::super::scope::{CallArgs, Resolved, Scope};
use super::collect_aliases;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression, FunctionBody, Statement};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn call_literal_args<'a>(
    call: &'a CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
) -> Vec<Option<String>> {
    let mut out = Vec::with_capacity(call.arguments.len());
    for arg in &call.arguments {
        let Some(expr) = arg.as_expression() else {
            break;
        };
        let literal = match scope.resolve_expr_in_scope(expr) {
            Resolved::Literal(value) => Some(value),
            Resolved::Expr(Expression::StringLiteral(s), _) => {
                Some(crate::ast::js_literal(s.as_ref()).into_owned())
            }
            _ => None,
        };
        out.push(literal);
    }
    out
}

pub(super) fn collect_body_returns<'a>(
    body: &'a FunctionBody<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    for stmt in &body.statements {
        if let Statement::ReturnStatement(ret) = stmt {
            if let Some(arg) = &ret.argument {
                collect_aliases(arg, scope, depth, visited, out);
            }
        }
    }
}

pub(super) fn collect_fn_expr_returns<'a>(
    value: &'a Expression<'a>,
    def_scope: &Scope<'a, '_, '_>,
    args: CallArgs<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => {
                let inner = def_scope.child_from_call(body, &arrow.params, None, args);
                collect_body_returns(body, &inner, depth, visited, out);
            }
            body => {
                if let Some(expr) = body.as_expression() {
                    let inner = def_scope.child_from_expr_call(&arrow.params, args);
                    collect_aliases(expr, &inner, depth, visited, out);
                }
            }
        },
        Expression::FunctionExpression(func) => {
            if let Some(body) = func.body.as_deref() {
                let fn_name = func.id.as_ref().map(|id| id.name.as_str());
                let inner = def_scope.child_from_call(body, &func.params, fn_name, args);
                collect_body_returns(body, &inner, depth, visited, out);
            }
        }
        _ => {}
    }
}
