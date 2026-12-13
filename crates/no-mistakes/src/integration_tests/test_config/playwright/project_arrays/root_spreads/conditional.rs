use super::{shared, unwrap_ts_wrappers, Ctx, Expression, ObjectPropertyKind};

// Only prove absence. An opaque branch or a computed key can still override
// inherited selection options, so do not evaluate either branch or guess which one will run.
pub(super) fn preserves_selection(expression: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                // A falsy left operand cannot contribute selection properties.
                pending.push(&logical.right);
            }
            Expression::NullLiteral(_) => {}
            Expression::BooleanLiteral(value) if !value.value => {}
            Expression::Identifier(id)
                if id.name == "undefined"
                    && !ctx.bindings.contains_key("undefined")
                    && !ctx.functions.contains_key("undefined")
                    && !ctx.imports.contains_key("undefined") => {}
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let key = match property {
                        ObjectPropertyKind::ObjectProperty(p) => &p.key,
                        ObjectPropertyKind::MethodProperty(p) => &p.key,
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
