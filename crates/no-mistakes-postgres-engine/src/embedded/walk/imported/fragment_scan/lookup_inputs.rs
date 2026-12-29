//! Check values supplied to a lookup, including local aliases and inputs
//! evaluated before selecting a method on the result.
use super::super::super::shape::may_be_fragment;
use super::{
    unwrap_ts_wrappers, BindingPattern, Expression, ObjectPropertyKind, ScopeVisitor, Statement,
};
use crate::embedded::tags::fragments::holds_fragment;

pub(super) fn declarations(
    visitor: &ScopeVisitor<'_>,
    callee: &Expression<'_>,
    prefix: &[Statement<'_>],
    inputs: &mut Vec<String>,
) -> bool {
    prefix.iter().all(|statement| {
        let Statement::VariableDeclaration(vars) = statement else {
            return false;
        };
        vars.declarations.iter().all(|var| {
            let Some(value) = &var.init else {return false};
            // The receiver's own factory is checked by client_method.
            if let (Expression::StaticMemberExpression(method), BindingPattern::BindingIdentifier(id)) =
                (unwrap_ts_wrappers(callee), &var.id)
            {
                if matches!(receiver(&method.object), Expression::Identifier(root) if root.name == id.name) {
                    return true;
                }
            }
            argument(visitor, value, inputs)
        })
    })
}

// The supplying module can settle an imported option even if it is
// nested in an object. A spread could add an arbitrary fragment.
pub(super) fn argument(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    inputs: &mut Vec<String>,
) -> bool {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::AwaitExpression(wait) => argument(visitor, &wait.argument, inputs),
        Expression::CallExpression(call) => {
            let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {return false};
            if !visitor.imported_names.contains(id.name.as_str()) {return false}
            inputs.push(id.name.to_string());
            factory(visitor, expr)
        }
        Expression::ObjectExpression(object) => object.properties.iter().all(|prop| {
            matches!(prop, ObjectPropertyKind::ObjectProperty(field) if argument(visitor, &field.value, inputs))
        }),
        Expression::Identifier(id) if visitor.imported_names.contains(id.name.as_str()) => {
            inputs.push(id.name.to_string());
            true
        }
        _ => !may_be_fragment(visitor, expr),
    }
}

// A method on a client obtained from a factory is an opaque lookup. A
// namespace method, local object literal or SQL builder can produce SQL.
pub(super) fn client_method(
    visitor: &ScopeVisitor<'_>,
    object: &Expression<'_>,
    prefix: &[Statement<'_>],
) -> bool {
    let value = receiver(object);
    if let Expression::Identifier(root) = value {
        if visitor.imported_names.contains(root.name.as_str()) {
            return false;
        }
        return prefix.iter().any(|stmt| {
            let Statement::VariableDeclaration(vars) = stmt else {
                return false;
            };
            vars.declarations.iter().any(|var| {
                matches!(&var.id, BindingPattern::BindingIdentifier(id) if id.name == root.name)
                    && var.init.as_ref().is_some_and(|init| factory(visitor, init))
            })
        });
    }
    factory(visitor, value)
}

fn factory(visitor: &ScopeVisitor<'_>, value: &Expression<'_>) -> bool {
    let mut value = unwrap_ts_wrappers(value);
    if let Expression::AwaitExpression(wait) = value {
        value = unwrap_ts_wrappers(&wait.argument);
    }
    let Expression::CallExpression(call) = value else {
        return false;
    };
    !holds_fragment(
        value,
        false,
        &mut |_| false,
        visitor.functions.imported_sql_tags(),
    ) && call.arguments.iter().all(|arg| {
        arg.as_expression()
            .is_some_and(|arg| !may_be_fragment(visitor, arg))
    })
}

fn receiver<'e, 'a>(object: &'e Expression<'a>) -> &'e Expression<'a> {
    let mut value = unwrap_ts_wrappers(object);
    while let Expression::StaticMemberExpression(field) = value {
        value = unwrap_ts_wrappers(&field.object);
    }
    value
}
