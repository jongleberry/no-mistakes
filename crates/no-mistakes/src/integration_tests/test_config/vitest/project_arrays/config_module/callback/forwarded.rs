//! A preset can forward literal module options, e.g. createPreset({ environment: "node" }).
use super::{objects, shared, unwrap_ts_wrappers, Ctx};
use crate::integration_tests::test_config::vitest::Options;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, ObjectExpression,
};

pub(in super::super) fn argument<'a>(
    call: &'a CallExpression<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    match call.arguments.first()?.as_expression()? {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

// Read only a direct parameter member in a single return. A mutated parameter or
// opaque spread keeps the ordinary dynamic setup fallback.
pub(super) fn resolve(
    input: &ObjectExpression<'_>,
    params: &FormalParameters<'_>,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    options: &mut Options,
) {
    let Some(BindingPattern::BindingIdentifier(param)) =
        params.items.first().map(|item| &item.pattern)
    else {
        return;
    };
    let Some(config) = objects::expression_object(value, &ctx.bindings) else {
        return;
    };
    let Some(test) = shared::property_expression_deep(config, "test", &ctx.bindings)
        .and_then(|test| objects::expression_object(test, &ctx.bindings))
    else {
        return;
    };
    for (field, dependencies) in options.modules.definite_mut() {
        let [dependency] = dependencies.as_mut_slice() else {
            continue;
        };
        let Some(Expression::StaticMemberExpression(member)) =
            shared::property_expression_deep(test, field.as_str(), &ctx.bindings)
                .map(unwrap_ts_wrappers)
        else {
            continue;
        };
        if !member.object.is_specific_id(param.name.as_str()) {
            continue;
        }
        if let Some(Expression::StringLiteral(literal)) = shared::property_expression_deep(
            input,
            member.property.name.as_str(),
            &Default::default(),
        ) {
            dependency.specifier = Some(crate::ast::js_literal(literal).into_owned());
            dependency.dynamic_expression = None;
        }
    }
}
