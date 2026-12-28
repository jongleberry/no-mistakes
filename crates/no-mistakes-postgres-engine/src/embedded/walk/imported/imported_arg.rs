//! Whether a call hands over an imported value a fixed helper text cannot bind.

use super::super::ScopeVisitor;
use super::args::classify;
use crate::embedded::helpers::SiteArg;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind,
};

pub(in crate::embedded::walk) fn has_imported_arg(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> bool {
    classify(visitor, call).is_some_and(|(args, _)| args.iter().any(SiteArg::holds_imported))
        || passes_import(call, &|name| {
            !visitor.shadowed_locally(name)
                && (visitor.imported_names.contains(name)
                    || visitor.constant_namespaces.contains(name))
        })
}

/// Follow value positions independently so an unreadable sibling cannot
/// hide an import. A method result is distinct from its receiver.
pub(in crate::embedded::walk) fn passes_import(
    call: &CallExpression<'_>,
    imported: &impl Fn(&str) -> bool,
) -> bool {
    call.arguments.iter().any(|arg| match arg {
        Argument::SpreadElement(spread) => contains(&spread.argument, imported),
        _ => arg
            .as_expression()
            .is_some_and(|expr| contains(expr, imported)),
    })
}

fn contains(expr: &Expression<'_>, imported: &impl Fn(&str) -> bool) -> bool {
    any_value(expr, &|value| match value {
        Expression::Identifier(id) => imported(id.name.as_str()),
        Expression::CallExpression(call) => matches!(unwrap_ts_wrappers(&call.callee),
            Expression::Identifier(id) if imported(id.name.as_str())),
        Expression::StaticMemberExpression(member) => contains(&member.object, imported),
        _ => false,
    })
}

/// Walk only expressions that contribute a value, excluding keys and tests.
pub(super) fn any_value(expr: &Expression<'_>, test: &impl Fn(&Expression<'_>) -> bool) -> bool {
    let value = unwrap_ts_wrappers(expr);
    if test(value) {
        return true;
    }
    match value {
        Expression::ObjectExpression(object) => {
            object.properties.iter().any(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => any_value(&property.value, test),
                ObjectPropertyKind::SpreadProperty(spread) => any_value(&spread.argument, test),
                ObjectPropertyKind::MethodProperty(_) => false,
            })
        }
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => any_value(&spread.argument, test),
            _ => element
                .as_expression()
                .is_some_and(|expr| any_value(expr, test)),
        }),
        Expression::ConditionalExpression(branch) => {
            any_value(&branch.consequent, test) || any_value(&branch.alternate, test)
        }
        Expression::LogicalExpression(logical) => {
            any_value(&logical.left, test) || any_value(&logical.right, test)
        }
        _ => false,
    }
}
