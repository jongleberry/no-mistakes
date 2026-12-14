use super::super::ExprMap;
use super::{shared, unwrap_ts_wrappers, Ctx, Expression, ObjectPropertyKind};
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::{
    self, Scope,
};
use oxc_ast::ast::ObjectMethodKind;

// Only prove absence. An opaque branch, local getter, coercion side effect, or
// computed key can still override inherited selection options.
pub(in crate::integration_tests::test_config::playwright::project_arrays) fn preserves_selection(
    expression: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> bool {
    let scope = Scope::new(&ctx.bindings, &ctx.bindings).with_extra_shadows(
        ctx.functions.contains_key("process") || ctx.imports.contains_key("process"),
        ctx.functions.contains_key("undefined") || ctx.imports.contains_key("undefined"),
    );
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::ConditionalExpression(choice) => {
                if !static_initializer::is_static_initializer(&choice.test, scope) {
                    return false;
                }
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                // A falsy left operand cannot contribute selection properties.
                if !static_initializer::is_static_initializer(&logical.left, scope) {
                    return false;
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
                                return false;
                            }
                            &p.key
                        }
                        ObjectPropertyKind::MethodProperty(p)
                            if p.kind != ObjectMethodKind::Get =>
                        {
                            &p.key
                        }
                        ObjectPropertyKind::MethodProperty(_) => return false,
                        ObjectPropertyKind::SpreadProperty(p) => {
                            pending.push(&p.argument);
                            continue;
                        }
                    };
                    if matches!(
                        shared::property_key_name(key).as_deref(),
                        None | Some(
                            "projects"
                                | "testDir"
                                | "testMatch"
                                | "testIgnore"
                                | "name"
                                | "use"
                                | "baseURL"
                                | "testIdAttribute"
                        )
                    ) {
                        return false;
                    }
                }
            }
            _ => return false,
        }
    }
    true
}

// Calls and writes can change a previously bound list while the spread runs.
pub(in crate::integration_tests::test_config::playwright::project_arrays) fn is_static_initializer(
    expression: &Expression<'_>,
    local: &ExprMap<'_>,
    outer: &ExprMap<'_>,
) -> bool {
    static_initializer::is_static_initializer(expression, Scope::new(local, outer))
}
