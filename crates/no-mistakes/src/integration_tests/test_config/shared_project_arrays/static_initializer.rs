use super::ExprMap;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Expression, FunctionBody, ObjectPropertyKind,
    Statement, UnaryOperator,
};
use std::collections::BTreeSet;

pub(in crate::integration_tests::test_config) mod source;
use source::{resolve_source, Scope};

/// Returns `true` when statements preceding the factory's `return` may mutate
/// bindings, run arbitrary code, or exit early on another branch.
pub(in crate::integration_tests::test_config) fn body_has_uncertain_statements<'a>(
    body: &'a FunctionBody<'a>,
    outer_bindings: &ExprMap<'a>,
) -> bool {
    let mut local = ExprMap::new();
    let mut outer = outer_bindings.clone();
    for statement in &body.statements {
        match statement {
            Statement::ReturnStatement(_) => return false,
            Statement::VariableDeclaration(declaration) => {
                for binding in &declaration.declarations {
                    let BindingPattern::BindingIdentifier(id) = &binding.id else {
                        return true;
                    };
                    if let Some(init) = &binding.init {
                        let scope = Scope {
                            local: &local,
                            outer: &outer,
                        };
                        if !is_static_initializer(init, scope) {
                            return true;
                        }
                        local.insert(id.name.to_string(), init);
                    } else {
                        local.remove(id.name.as_str());
                        outer.remove(id.name.as_str());
                    }
                }
            }
            Statement::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    local.remove(id.name.as_str());
                    outer.remove(id.name.as_str());
                }
            }
            Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::EmptyStatement(_) => {}
            _ => return true,
        }
    }
    false
}

fn is_static_initializer(expression: &Expression<'_>, scope: Scope<'_, '_>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::Identifier(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_) => {}
            literal if literal.is_literal() => {}
            Expression::ArrayExpression(array) => {
                if !push_array_elements(array, scope, &mut pending) {
                    return false;
                }
            }
            Expression::ObjectExpression(object) => {
                if !push_object_properties(object, scope, &mut pending) {
                    return false;
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.test, &choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical) => {
                pending.extend([&logical.left, &logical.right]);
            }
            Expression::BinaryExpression(binary) => pending.extend([&binary.left, &binary.right]),
            Expression::TemplateLiteral(template) => pending.extend(template.expressions.iter()),
            Expression::StaticMemberExpression(member) => {
                if has_accessor_property(&member.object, scope) {
                    return false;
                }
                pending.push(&member.object);
            }
            Expression::ComputedMemberExpression(member)
                if matches!(
                    unwrap_ts_wrappers(&member.expression),
                    Expression::StringLiteral(_) | Expression::NumericLiteral(_)
                ) =>
            {
                if has_accessor_property(&member.object, scope) {
                    return false;
                }
                pending.push(&member.object);
            }
            Expression::UnaryExpression(unary) if unary.operator != UnaryOperator::Delete => {
                pending.push(&unary.argument);
            }
            _ => return false,
        }
    }
    true
}

fn push_array_elements<'a>(
    array: &'a oxc_ast::ast::ArrayExpression<'a>,
    scope: Scope<'_, 'a>,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    for element in &array.elements {
        match element {
            ArrayExpressionElement::Elision(_) => {}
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

fn has_accessor_property(object: &Expression<'_>, scope: Scope<'_, '_>) -> bool {
    let Some(Expression::ObjectExpression(object)) = resolve_source(object, scope) else {
        return false;
    };
    object
        .properties
        .iter()
        .any(|property| matches!(property, ObjectPropertyKind::MethodProperty(_)))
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
        ObjectPropertyKind::MethodProperty(_) => false,
    });
    seen.remove(&address);
    result
}
