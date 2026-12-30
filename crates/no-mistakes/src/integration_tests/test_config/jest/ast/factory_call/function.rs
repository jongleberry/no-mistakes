use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrowFunctionBody, BindingPattern, Expression, FunctionBody, Statement};

pub(super) fn single_expr_function<'a>(
    expr: &'a Expression<'a>,
) -> Option<(Option<String>, &'a Expression<'a>)> {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) if arrow.params.items.len() <= 1 => {
            let param = single_param(&arrow.params.items)?;
            let body = match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => single_return(body)?,
                body => body.as_expression()?,
            };
            Some((param, body))
        }
        Expression::FunctionExpression(func) if func.params.items.len() <= 1 => {
            let param = single_param(&func.params.items)?;
            let body = single_return(func.body.as_ref()?)?;
            Some((param, body))
        }
        _ => None,
    }
}

fn single_param(
    items: &oxc_allocator::Vec<'_, oxc_ast::ast::FormalParameter<'_>>,
) -> Option<Option<String>> {
    let Some(first) = items.first() else {
        return Some(None);
    };
    match &first.pattern {
        BindingPattern::BindingIdentifier(id) => Some(Some(id.name.to_string())),
        _ => None,
    }
}

fn single_return<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(stmt)] = body.statements.as_slice() else {
        return None;
    };
    stmt.argument.as_ref()
}

#[cfg(test)]
mod tests;
