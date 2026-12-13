use super::{shared, unwrap_ts_wrappers, Ctx, Expression, ObjectPropertyKind};

// Only prove absence. An opaque branch or a computed key can still override
// inherited selection options, so do not evaluate either branch or guess which one will run.
pub(super) fn preserves_selection(expression: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::ConditionalExpression(choice) => {
                if !is_static_read(&choice.test) {
                    return false;
                }
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                // A falsy left operand cannot contribute selection properties.
                if !is_static_read(&logical.left) {
                    return false;
                }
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
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if !is_static_read(&p.value) {
                                return false;
                            }
                            &p.key
                        }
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

// Calls and writes can change a previously bound list while the spread runs.
fn is_static_read(expression: &Expression<'_>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::Identifier(_)
            | Expression::BooleanLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::NullLiteral(_) => {}
            Expression::StaticMemberExpression(member) => pending.push(&member.object),
            Expression::LogicalExpression(logical) => {
                pending.extend([&logical.left, &logical.right])
            }
            Expression::BinaryExpression(binary) => pending.extend([&binary.left, &binary.right]),
            Expression::UnaryExpression(unary)
                if unary.operator != oxc_ast::ast::UnaryOperator::Delete =>
            {
                pending.push(&unary.argument)
            }
            _ => return false,
        }
    }
    true
}
