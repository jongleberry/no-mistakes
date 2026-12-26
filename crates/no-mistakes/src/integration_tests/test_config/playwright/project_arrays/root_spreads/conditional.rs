use super::{shared, unwrap_ts_wrappers, Ctx, Expression, ObjectPropertyKind};
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::{
    self, Scope,
};
use oxc_ast::ast::ObjectMethodKind;

pub(in crate::integration_tests::test_config::playwright::project_arrays) enum Effect {
    Unchanged,
    Dependencies,
    Opaque,
}

// Only prove absence. An opaque branch, local getter, coercion side effect, or
// computed key can still override inherited selection options.
pub(in crate::integration_tests::test_config::playwright::project_arrays) fn effect(
    expression: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Effect {
    let mut effect = Effect::Unchanged;
    let scope = Scope::from_context(
        &ctx.bindings,
        &ctx.bindings,
        &ctx.functions,
        &ctx.imports,
        &ctx.reassigned,
    );
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::ConditionalExpression(choice) => {
                if !static_initializer::is_static_initializer(&choice.test, scope) {
                    return Effect::Opaque;
                }
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                // A falsy left operand cannot contribute selection properties.
                if !static_initializer::is_static_initializer(&logical.left, scope) {
                    return Effect::Opaque;
                }
                pending.push(&logical.right);
            }
            Expression::NullLiteral(_) => {}
            Expression::BooleanLiteral(value) if !value.value => {}
            Expression::Identifier(id) if id.name == "undefined" && !scope.shadows("undefined") => {
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let key = match property {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if !static_initializer::is_static_initializer(&p.value, scope) {
                                return Effect::Opaque;
                            }
                            &p.key
                        }
                        ObjectPropertyKind::MethodProperty(p)
                            if p.kind != ObjectMethodKind::Get =>
                        {
                            &p.key
                        }
                        ObjectPropertyKind::MethodProperty(_) => return Effect::Opaque,
                        ObjectPropertyKind::SpreadProperty(p) => {
                            pending.push(&p.argument);
                            continue;
                        }
                    };
                    match shared::property_key_name(key).as_deref() {
                        Some("dependencies") => effect = Effect::Dependencies,
                        None
                        | Some(
                            "projects" | "testDir" | "testMatch" | "testIgnore" | "name" | "use"
                            | "baseURL" | "testIdAttribute",
                        ) => return Effect::Opaque,
                        _ => {}
                    }
                }
            }
            _ => return Effect::Opaque,
        }
    }
    effect
}
