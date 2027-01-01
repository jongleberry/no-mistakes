//! Conditional clear expression recognition (`prev => prev === id ? null : prev`).

use super::super::super::facts::RowKey;
use super::{eq_operands, extract_row_key, is_clear_literal, is_sym, unwrap_expr};
use oxc_ast::ast::{ArrowFunctionBody, BindingPattern, Expression, Statement};
use oxc_semantic::{Scoping, SymbolId};

pub(in super::super) fn is_conditional_clear(
    arg: &Expression<'_>,
    expected_sym_paths: &[(SymbolId, Vec<String>)],
    scoping: &Scoping,
) -> bool {
    let Some((param_sym, body_expr)) = single_param_return_expr(arg) else {
        return false;
    };
    let Expression::ConditionalExpression(cond) = unwrap_expr(body_expr) else {
        return false;
    };
    let Some((l, r, is_eq)) = eq_operands(&cond.test) else {
        return false;
    };
    if !matches_prev_and_key(l, r, param_sym, expected_sym_paths, scoping) {
        return false;
    }
    if is_eq {
        is_clear_literal(&cond.consequent) && is_sym(&cond.alternate, param_sym, scoping)
    } else {
        is_sym(&cond.consequent, param_sym, scoping) && is_clear_literal(&cond.alternate)
    }
}

pub(in super::super) fn is_block_conditional_clear(
    arg: &Expression<'_>,
    expected_sym_paths: &[(SymbolId, Vec<String>)],
    scoping: &Scoping,
) -> bool {
    let Some((prev_sym, stmts)) = single_param_stmts(arg) else {
        return false;
    };
    let [Statement::IfStatement(if_stmt), Statement::ReturnStatement(ret)] = stmts else {
        return false;
    };
    let Some(ret_arg) = &ret.argument else {
        return false;
    };
    if !is_sym(ret_arg, prev_sym, scoping) {
        return false;
    }
    let Some((l, r, true)) = eq_operands(&if_stmt.test) else {
        return false;
    };
    if !matches_prev_and_key(l, r, prev_sym, expected_sym_paths, scoping) {
        return false;
    }
    let then_ret = match &if_stmt.consequent {
        Statement::ReturnStatement(r) => r.argument.as_ref(),
        Statement::BlockStatement(block) => match block.body.as_slice() {
            [Statement::ReturnStatement(r)] => r.argument.as_ref(),
            _ => None,
        },
        _ => None,
    };
    then_ret.is_some_and(is_clear_literal)
}

fn single_param_return_expr<'a>(arg: &'a Expression<'a>) -> Option<(SymbolId, &'a Expression<'a>)> {
    match unwrap_expr(arg) {
        Expression::ArrowFunctionExpression(arrow) => {
            let [param] = arrow.params.items.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return None;
            };
            let expr = match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => match body.statements.as_slice() {
                    [Statement::ReturnStatement(r)] => r.argument.as_ref(),
                    _ => None,
                },
                body => body.as_expression(),
            }?;
            Some((id.symbol_id(), expr))
        }
        Expression::FunctionExpression(func) => {
            let [param] = func.params.items.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return None;
            };
            let [Statement::ReturnStatement(r)] = func.body.as_ref()?.statements.as_slice() else {
                return None;
            };
            Some((id.symbol_id(), r.argument.as_ref()?))
        }
        _ => None,
    }
}

fn single_param_stmts<'a>(arg: &'a Expression<'a>) -> Option<(SymbolId, &'a [Statement<'a>])> {
    match unwrap_expr(arg) {
        Expression::ArrowFunctionExpression(arrow) => {
            let [param] = arrow.params.items.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return None;
            };
            let ArrowFunctionBody::FunctionBody(body) = &arrow.body else {
                return None;
            };
            Some((id.symbol_id(), body.statements.as_slice()))
        }
        Expression::FunctionExpression(func) => {
            let [param] = func.params.items.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return None;
            };
            Some((id.symbol_id(), func.body.as_ref()?.statements.as_slice()))
        }
        _ => None,
    }
}

fn matches_prev_and_key(
    l: &Expression<'_>,
    r: &Expression<'_>,
    prev_sym: SymbolId,
    expected: &[(SymbolId, Vec<String>)],
    scoping: &Scoping,
) -> bool {
    (is_sym(l, prev_sym, scoping) && matches_any_path(r, expected, scoping))
        || (is_sym(r, prev_sym, scoping) && matches_any_path(l, expected, scoping))
}

fn matches_any_path(
    expr: &Expression<'_>,
    expected: &[(SymbolId, Vec<String>)],
    scoping: &Scoping,
) -> bool {
    let Some(RowKey::Path(root, props)) = extract_row_key(expr, scoping) else {
        return false;
    };
    !expected.is_empty()
        && expected
            .iter()
            .any(|(sym, exp_props)| format!("sym:{}", sym.index()) == root && exp_props == &props)
}
