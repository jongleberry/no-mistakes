use super::super::ExprMap;
use super::{shared, unwrap_ts_wrappers, Ctx, Expression, ObjectPropertyKind};

mod source;
use source::{safe_read, source, Scope};

// Only prove absence. An opaque branch or a computed key can still override
// inherited selection options, so do not evaluate either branch or guess which one will run.
pub(in crate::integration_tests::test_config::playwright::project_arrays) fn preserves_selection(
    expression: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> bool {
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
pub(in crate::integration_tests::test_config::playwright::project_arrays) fn is_static_initializer(
    expression: &Expression<'_>,
    local: &ExprMap<'_>,
    outer: &ExprMap<'_>,
) -> bool {
    static_read(expression, Some(Scope { local, outer }))
}

fn is_static_read(expression: &Expression<'_>) -> bool {
    static_read(expression, None)
}

fn static_read(expression: &Expression<'_>, bindings: Option<Scope<'_, '_>>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        let value = unwrap_ts_wrappers(value);
        if bindings.is_some_and(|scope| !safe_read(value, scope)) {
            return false;
        }
        match value {
            Expression::Identifier(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_) => {}
            literal if literal.is_literal() => {}
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = element {
                        // Iterating an opaque value can run a custom iterator.
                        if !bindings.is_some_and(|map| {
                            matches!(
                                source(&spread.argument, map),
                                Some(Expression::ArrayExpression(_))
                            )
                        }) {
                            return false;
                        }
                        pending.push(&spread.argument);
                        continue;
                    }
                    let Some(item) = element.as_expression() else {
                        return false;
                    };
                    pending.push(item);
                }
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let field = match property {
                        ObjectPropertyKind::ObjectProperty(field) => field,
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            // Copying a getter executes it even when its result is unused.
                            if !bindings.is_some_and(|map| plain_object(&spread.argument, map)) {
                                return false;
                            }
                            pending.push(&spread.argument);
                            continue;
                        }
                        ObjectPropertyKind::MethodProperty(method)
                            if bindings.is_some() && !method.key.is_computed() =>
                        {
                            continue
                        }
                        _ => return false,
                    };
                    if field.key.is_computed() {
                        return false;
                    }
                    pending.push(&field.value);
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.test, &choice.consequent, &choice.alternate])
            }
            Expression::TemplateLiteral(template) => pending.extend(template.expressions.iter()),
            Expression::ComputedMemberExpression(member)
                if matches!(
                    unwrap_ts_wrappers(&member.expression),
                    Expression::StringLiteral(_)
                ) || (bindings.is_some()
                    && matches!(
                        unwrap_ts_wrappers(&member.expression),
                        Expression::NumericLiteral(_)
                    )) =>
            {
                pending.push(&member.object)
            }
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

fn plain_object(value: &Expression<'_>, bindings: Scope<'_, '_>) -> bool {
    let Some(Expression::ObjectExpression(object)) = source(value, bindings) else {
        return false;
    };
    object
        .properties
        .iter()
        .all(|property| !matches!(property, ObjectPropertyKind::MethodProperty(method) if method.kind == oxc_ast::ast::ObjectMethodKind::Get))
}
