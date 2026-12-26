use super::{
    export_expression, BTreeMap, BTreeSet, Expression, ObjectExpression, Program, Statement,
};
use oxc_ast::ast::{ArrowFunctionBody, ExportDefaultDeclarationKind, FunctionBody};

use oxc_ast::ast::{Declaration, VariableDeclarationKind};
use oxc_ast_visit::Visit;
mod commonjs;
mod evidence;
use evidence::Evidence;

pub fn mount_bindings<'a>(program: &'a Program<'a>) -> BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = super::top_level_object_bindings(program);
    for statement in &program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        if let Declaration::VariableDeclaration(vars) = &export.declaration {
            for var in &vars.declarations {
                if let (Some(name), Some(value)) =
                    (super::binding_identifier_name(&var.id), &var.init)
                {
                    bindings.insert(name.to_owned(), value);
                }
            }
        }
    }
    bindings
}

fn returned<'a>(
    program: &'a Program<'a>,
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
    let mut visitor = Evidence::new(program, bindings, written);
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
                Statement::ExportDeclaration(export) => {
                    let Declaration::FunctionDeclaration(function) = &export.declaration else {
                        return None;
                    };
                    if function.id.as_ref()?.name.as_str() != name? {
                        return None;
                    }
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
                returned(
                    program,
                    function.body.as_deref()?,
                    bindings,
                    written,
                    evidence,
                )?,
                !function.params.items.is_empty(),
            ))
        })
    };
    let named = program.body.iter().find_map(|statement| {
        let Statement::ExportNamedDeclaration(export) = statement else {
            return None;
        };
        export.specifiers.iter().find(|spec| {
            !export.export_kind.is_type()
                && !spec.export_kind.is_type()
                && crate::ast::module_export_name(&spec.exported) == "default"
        })
    });
    let (mut value, mut shadowed) = if let Some(spec) = named {
        let name = crate::ast::module_export_name(&spec.local);
        if written.contains(name.as_ref()) {
            *evidence = Some(spec.span.start);
            return None;
        }
        bindings
            .get(name.as_ref())
            .map(|&expr| (expr, false))
            .or_else(|| declared(Some(&name), evidence))?
    } else {
        export_expression(program)
            .map(|expr| (expr, false))
            .or_else(|| declared(None, evidence))?
    };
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
                *evidence = Evidence::new(program, bindings, written).result(inner);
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
                        returned(program, body, bindings, written, evidence)?
                    }
                    body => body.as_expression()?,
                }
            }
            Expression::FunctionExpression(function) => {
                shadowed |= !function.params.items.is_empty();
                returned(
                    program,
                    function.body.as_deref()?,
                    bindings,
                    written,
                    evidence,
                )?
            }
            _ => {
                *evidence = Evidence::new(program, bindings, written).result(inner);
                return None;
            }
        };
    }
}
