use super::{
    export_expression, BTreeMap, BTreeSet, Expression, ObjectExpression, Program, Statement,
};
use oxc_ast::ast::{ArrowFunctionBody, ExportDefaultDeclarationKind, FunctionBody};

use oxc_ast::ast::VariableDeclarationKind;
use oxc_ast_visit::Visit;
mod commonjs;
mod evidence;
use evidence::Evidence;

fn returned<'a>(
    body: &'a FunctionBody<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &BTreeSet<String>,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => return ret.argument.as_ref(),
        [Statement::VariableDeclaration(decl), Statement::ReturnStatement(ret)]
            if decl.kind == VariableDeclarationKind::Const =>
        {
            if let ([binding], Some(Expression::Identifier(name))) = (
                decl.declarations.as_slice(),
                ret.argument.as_ref().map(Expression::get_inner_expression),
            ) {
                if super::binding_identifier_name(&binding.id) == Some(name.name.as_str()) {
                    return binding.init.as_ref();
                }
            }
        }
        _ => {}
    }
    // A complex factory alone is no evidence of a mount. Retain explicit
    // keys and opaque spreads when control flow prevents a single result.
    let mut visitor = Evidence::new(bindings, written);
    visitor.visit_function_body(body);
    *evidence = visitor.location;
    None
}

/// Follow the config argument through wrappers and simple local factories.
/// A function parameter can shadow an outer binding, so only use literal
/// properties when the returned object comes from a parameterized function.
pub fn mount_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &BTreeSet<String>,
    evidence: &mut Option<u32>,
) -> Option<(&'a ObjectExpression<'a>, bool)> {
    if let Some(start) = commonjs::written(program) {
        *evidence = Some(start);
        return None;
    }
    let declared = |name: Option<&str>, evidence: &mut Option<u32>| {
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
                returned(function.body.as_deref()?, bindings, written, evidence)?,
                !function.params.items.is_empty(),
            ))
        })
    };
    let (mut value, mut shadowed) = export_expression(program)
        .map(|expr| (expr, false))
        .or_else(|| declared(None, evidence))?;
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        value = match inner {
            Expression::ObjectExpression(object) => return Some((object, shadowed)),
            Expression::Identifier(id) if !shadowed && seen.insert(id.name.as_str()) => {
                if written.contains(id.name.as_str()) {
                    *evidence = Some(id.span.start);
                    return None;
                }
                if let Some(binding) = bindings.get(id.name.as_str()) {
                    binding
                } else {
                    (value, shadowed) = declared(Some(id.name.as_str()), evidence)?;
                    continue;
                }
            }
            Expression::CallExpression(call) if evidence::object_assign(call) => {
                *evidence = Evidence::new(bindings, written).result(inner);
                return None;
            }
            Expression::AwaitExpression(wait) => &wait.argument,
            Expression::CallExpression(call) => match call.arguments.first() {
                Some(argument) => argument.as_expression()?,
                None => &call.callee,
            },
            Expression::ArrowFunctionExpression(arrow) => {
                shadowed |= !arrow.params.items.is_empty();
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => {
                        returned(body, bindings, written, evidence)?
                    }
                    body => body.as_expression()?,
                }
            }
            Expression::FunctionExpression(function) => {
                shadowed |= !function.params.items.is_empty();
                returned(function.body.as_deref()?, bindings, written, evidence)?
            }
            _ => {
                *evidence = Evidence::new(bindings, written).result(inner);
                return None;
            }
        };
    }
}
