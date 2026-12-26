use super::{
    export_expression, BTreeMap, BTreeSet, Expression, ObjectExpression, Program, Statement,
};
use oxc_ast::ast::{ArrowFunctionBody, ExportDefaultDeclarationKind, FunctionBody};

fn returned<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
        return None;
    };
    ret.argument.as_ref()
}

/// Follow the config argument through wrappers and simple local factories.
/// A function parameter can shadow an outer binding, so only use literal
/// properties when the returned object comes from a parameterized function.
pub fn mount_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<(&'a ObjectExpression<'a>, bool)> {
    let declared = |name: Option<&str>| {
        program.body.iter().find_map(|statement| {
            let function = match statement {
                Statement::ExportDefaultDeclaration(export) if name.is_none() => {
                    let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                        &export.declaration
                    else {
                        return None;
                    };
                    function
                }
                Statement::FunctionDeclaration(function)
                    if name.is_some() && function.id.as_ref()?.name.as_str() == name? =>
                {
                    function
                }
                _ => return None,
            };
            Some((
                returned(function.body.as_deref()?)?,
                !function.params.items.is_empty(),
            ))
        })
    };
    let (mut value, mut shadowed) = export_expression(program)
        .map(|expr| (expr, false))
        .or_else(|| declared(None))?;
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        value = match inner {
            Expression::ObjectExpression(object) => return Some((object, shadowed)),
            Expression::Identifier(id) if !shadowed && seen.insert(id.name.as_str()) => {
                if let Some(binding) = bindings.get(id.name.as_str()) {
                    binding
                } else {
                    (value, shadowed) = declared(Some(id.name.as_str()))?;
                    continue;
                }
            }
            Expression::CallExpression(call) => match call.arguments.first() {
                Some(argument) => argument.as_expression()?,
                None => &call.callee,
            },
            Expression::ArrowFunctionExpression(arrow) => {
                shadowed |= !arrow.params.items.is_empty();
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => returned(body)?,
                    body => body.as_expression()?,
                }
            }
            Expression::FunctionExpression(function) => {
                shadowed |= !function.params.items.is_empty();
                returned(function.body.as_deref()?)?
            }
            _ => return None,
        };
    }
}
