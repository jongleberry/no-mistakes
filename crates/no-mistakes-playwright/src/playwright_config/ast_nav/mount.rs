use super::{
    export_expression, BTreeMap, BTreeSet, Expression, ObjectExpression, Program, Statement,
};
use crate::playwright_config::writes::MountWrites;
use oxc_ast::ast::{ArrowFunctionBody, FunctionBody};

use oxc_ast::ast::VariableDeclarationKind;
mod arguments;
mod calls;
mod commonjs;
mod declarations;
mod evidence;
mod members;
mod patterns;
use evidence::Evidence;

pub fn mount_bindings<'a>(program: &'a Program<'a>) -> BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = BTreeMap::new();
    patterns::collect(&program.body, &mut bindings);
    bindings
}

fn returned<'a>(
    program: &'a Program<'a>,
    body: &'a FunctionBody<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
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
    *evidence = Evidence::new(program, bindings, written).block(body);
    None
}

/// Follow the config argument through wrappers and simple local factories.
/// A function parameter can shadow an outer binding, so only use literal
/// properties when the returned object comes from a parameterized function.
pub fn mount_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<(&'a ObjectExpression<'a>, bool)> {
    if let Some(start) = commonjs::written(program) {
        *evidence = Some(start);
        return None;
    }
    let mut scope = bindings.clone();
    let (mut value, mut shadowed) =
        declarations::initial(program, bindings, written, evidence, |name, evidence| {
            declared_result(program, name, bindings, written, evidence)
        })?;
    let mut seen = BTreeSet::new();
    let mut selections = BTreeSet::new();
    loop {
        let bindings = &scope;
        let inner = value.get_inner_expression();
        if let Some(start) = commonjs::module_load(inner) {
            *evidence = Some(start);
            return None;
        }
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
                    (value, shadowed) = declared_result(
                        program,
                        Some(id.name.as_str()),
                        bindings,
                        written,
                        evidence,
                    )?;
                    continue;
                }
            }
            Expression::CallExpression(call) if evidence::object_assign(call) => {
                *evidence = Evidence::new(program, bindings, written).result(inner);
                return None;
            }
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_)
                if !shadowed || bindings.keys().any(|key| key.starts_with(':')) =>
            {
                use oxc_span::GetSpan;
                if !selections.insert(inner.span().end) {
                    return None;
                }
                members::returned(
                    &Evidence::new(program, bindings, written),
                    inner,
                    bindings,
                    written,
                    evidence,
                    shadowed,
                )?
            }
            Expression::AwaitExpression(wait) => &wait.argument,
            Expression::CallExpression(call) => {
                let args = arguments::values(call, bindings, written);
                let factory =
                    calls::parameters(program, bindings, call, &args.values, written, None);
                if args.uncertain(factory) {
                    *evidence = Some(call.span.start);
                    return None;
                }
                if let Some(params) = factory {
                    calls::bind_arguments(&mut scope, params, &args.values, written);
                    &call.callee
                } else if !call.arguments.is_empty() {
                    args.values.first().copied().flatten()?
                } else {
                    &call.callee
                }
            }
            _ => {
                let (result, parameters) =
                    factory_result(inner, program, bindings, written, evidence)?;
                shadowed |= parameters;
                result
            }
        };
    }
}

fn factory_result<'a>(
    value: &'a Expression<'a>,
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<(&'a Expression<'a>, bool)> {
    let (body, parameters) = match value {
        Expression::ArrowFunctionExpression(arrow) => {
            let parameters = arrow.params.rest.is_some() || !arrow.params.items.is_empty();
            match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => (body.as_ref(), parameters),
                body => return Some((body.as_expression()?, parameters)),
            }
        }
        Expression::FunctionExpression(function) => (
            function.body.as_deref()?,
            function.params.rest.is_some() || !function.params.items.is_empty(),
        ),
        _ => {
            *evidence = Evidence::new(program, bindings, written).result(value);
            return None;
        }
    };
    Some((
        returned(program, body, bindings, written, evidence)?,
        parameters,
    ))
}

fn declared_result<'a>(
    program: &'a Program<'a>,
    name: Option<&str>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<(&'a Expression<'a>, bool)> {
    let function = declarations::find(program, name)?;
    let value = returned(
        program,
        function.body.as_deref()?,
        bindings,
        written,
        evidence,
    )?;
    Some((
        value,
        function.params.rest.is_some() || !function.params.items.is_empty(),
    ))
}
