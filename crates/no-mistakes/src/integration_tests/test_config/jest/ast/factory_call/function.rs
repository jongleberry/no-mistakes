use super::export::Callee;
use oxc_ast::ast::{ArrowFunctionBody, BindingPattern, Expression, FunctionBody, Statement};

pub(super) struct Param<'a> {
    pub(super) name: &'a str,
    pub(super) default: Option<&'a Expression<'a>>,
}

pub(super) fn extract_callable(callee: Callee<'_>) -> Option<(Vec<Param<'_>>, &Expression<'_>)> {
    match callee {
        Callee::Arrow(arrow) => {
            let params = extract_params(&arrow.params.items)?;
            let body = match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => single_return(body)?,
                body => body.as_expression()?,
            };
            Some((params, body))
        }
        Callee::Function(func) => {
            let params = extract_params(&func.params.items)?;
            let body = single_return(func.body.as_ref()?)?;
            Some((params, body))
        }
    }
}

fn extract_params<'a>(
    items: &'a oxc_allocator::Vec<'a, oxc_ast::ast::FormalParameter<'a>>,
) -> Option<Vec<Param<'a>>> {
    let mut params = Vec::with_capacity(items.len());
    for item in items {
        let param = match &item.pattern {
            BindingPattern::BindingIdentifier(id) => Param {
                name: id.name.as_str(),
                default: item.initializer.as_deref(),
            },
            BindingPattern::AssignmentPattern(assign) => {
                let BindingPattern::BindingIdentifier(id) = &assign.left else {
                    return None;
                };
                Param {
                    name: id.name.as_str(),
                    default: Some(&assign.right),
                }
            }
            _ => return None,
        };
        params.push(param);
    }
    Some(params)
}

fn single_return<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(stmt)] = body.statements.as_slice() else {
        return None;
    };
    stmt.argument.as_ref()
}

#[cfg(test)]
mod tests;
