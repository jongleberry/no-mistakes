use super::{Context, ExprMap};
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Expression, FunctionBody, ObjectMethodKind,
    ObjectPropertyKind, Statement,
};
use std::collections::BTreeSet;

mod coercion;
mod primitive;
mod scope;
pub(in crate::integration_tests::test_config) mod source;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
pub(in crate::integration_tests::test_config) use scope::Scope;
use source::resolve_source;

/// Returns `true` when statements preceding the factory's `return` may mutate
/// bindings, run arbitrary code, or exit early on another branch.
pub(in crate::integration_tests::test_config) fn body_has_uncertain_statements<'a>(
    body: &'a FunctionBody<'a>,
    ctx: &Context<'a, '_>,
) -> bool {
    let empty_outer = ExprMap::new();
    let mut local = ExprMap::new();
    let mut local_shadowed = BTreeSet::new();
    for statement in &body.statements {
        if let Statement::FunctionDeclaration(function) = statement {
            if let Some(id) = &function.id {
                local_shadowed.insert(id.name.as_str());
            }
        }
    }
    for statement in &body.statements {
        match statement {
            Statement::ReturnStatement(_) => return false,
            Statement::VariableDeclaration(declaration) => {
                for binding in &declaration.declarations {
                    let BindingPattern::BindingIdentifier(id) = &binding.id else {
                        return true;
                    };
                    if let Some(init) = &binding.init {
                        let scope = if ctx.module.is_some() {
                            Scope::nested(&local, &empty_outer)
                        } else {
                            Scope::from_context(
                                &local,
                                &ctx.bindings,
                                &ctx.functions,
                                &ctx.imports,
                                &ctx.reassigned,
                            )
                        }
                        .with_local_shadowed(&local_shadowed);
                        if !is_static_read_with_sparse(init, scope, true) {
                            return true;
                        }
                        local_shadowed.remove(id.name.as_str());
                        local.insert(id.name.to_string(), init);
                    } else {
                        local.remove(id.name.as_str());
                        local_shadowed.insert(id.name.as_str());
                    }
                }
            }
            Statement::FunctionDeclaration(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::EmptyStatement(_) => {}
            _ => return true,
        }
    }
    false
}

pub(in crate::integration_tests::test_config) fn is_static_initializer(
    expression: &Expression<'_>,
    scope: Scope<'_, '_>,
) -> bool {
    coercion::is_static_read(expression, scope, false, &mut BTreeSet::new())
}

fn is_static_read_with_sparse(
    expression: &Expression<'_>,
    scope: Scope<'_, '_>,
    allow_sparse: bool,
) -> bool {
    coercion::is_static_read(expression, scope, allow_sparse, &mut BTreeSet::new())
}

fn push_array_elements<'a>(
    array: &'a oxc_ast::ast::ArrayExpression<'a>,
    scope: Scope<'_, 'a>,
    allow_sparse: bool,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    for element in &array.elements {
        match element {
            ArrayExpressionElement::Elision(_) if allow_sparse => {}
            ArrayExpressionElement::SpreadElement(spread) => {
                if !matches!(
                    resolve_source(&spread.argument, scope),
                    Some(Expression::ArrayExpression(_))
                ) {
                    return false;
                }
                pending.push(&spread.argument);
            }
            other => {
                let Some(item) = other.as_expression() else {
                    return false;
                };
                pending.push(item);
            }
        }
    }
    true
}

fn push_object_properties<'a>(
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    scope: Scope<'_, 'a>,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(field) if !field.key.is_computed() => {
                pending.push(&field.value);
            }
            ObjectPropertyKind::MethodProperty(method) if !method.key.is_computed() => {}
            ObjectPropertyKind::SpreadProperty(spread) => {
                if !plain_object(&spread.argument, scope, &mut BTreeSet::new()) {
                    return false;
                }
                pending.push(&spread.argument);
            }
            _ => return false,
        }
    }
    true
}

fn plain_object(value: &Expression<'_>, scope: Scope<'_, '_>, seen: &mut BTreeSet<usize>) -> bool {
    let Some(Expression::ObjectExpression(object)) = resolve_source(value, scope) else {
        return false;
    };
    let address = std::ptr::from_ref(object.as_ref()) as usize;
    if !seen.insert(address) {
        return false;
    }
    let result = object.properties.iter().all(|property| match property {
        ObjectPropertyKind::ObjectProperty(field) => !field.key.is_computed(),
        ObjectPropertyKind::SpreadProperty(spread) => plain_object(&spread.argument, scope, seen),
        ObjectPropertyKind::MethodProperty(method) => {
            !method.key.is_computed() && method.kind != ObjectMethodKind::Get
        }
    });
    seen.remove(&address);
    result
}
