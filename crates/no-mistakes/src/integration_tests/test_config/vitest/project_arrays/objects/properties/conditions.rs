use super::{shared, unwrap_ts_wrappers, Ctx, Expression, ObjectPropertyKind, Options};

pub(super) fn read(
    options: &mut Options,
    key: Option<&str>,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) {
    let conditions = &mut options.conditions;
    let nested = ctx.test_scope.is_nested();
    if !matches!(key, Some("resolve" | "ssr" | "environment" | "browser")) {
        return;
    }
    let value = unwrap_ts_wrappers(shared::expression_value(value, &ctx.bindings));
    match key {
        Some("environment") if nested => {
            conditions.set_environment(shared::optional_string(value, ctx.source).as_deref());
        }
        Some("browser") if nested => {
            let enabled =
                match value {
                    Expression::BooleanLiteral(flag) => Some(flag.value),
                    _ => field(value, "enabled", ctx)
                        .ok()
                        .flatten()
                        .and_then(|enabled| match enabled {
                            Expression::BooleanLiteral(flag) => Some(flag.value),
                            _ => None,
                        }),
                };
            if enabled == Some(true) {
                conditions.browser = enabled;
            } else if enabled.is_none() {
                conditions.unknown = true;
            }
        }
        Some("resolve" | "ssr") if !nested => {
            let resolve = if key == Some("ssr") {
                field(value, "resolve", ctx)
            } else {
                Ok(Some(value))
            };
            let list = resolve.and_then(|object| match object {
                Some(object) => field(object, "conditions", ctx),
                None => Ok(None),
            });
            match list {
                Ok(Some(Expression::ArrayExpression(array))) => {
                    for element in &array.elements {
                        match element
                            .as_expression()
                            .and_then(|e| shared::optional_string(e, ctx.source))
                        {
                            Some(name) => conditions.names.push(name),
                            None => conditions.unknown = true,
                        }
                    }
                }
                Ok(None) => {}
                _ => conditions.unknown = true,
            }
        }
        _ => {}
    }
}

fn field<'a>(
    value: &'a Expression<'a>,
    key: &str,
    ctx: &Ctx<'a, '_>,
) -> Result<Option<&'a Expression<'a>>, ()> {
    let Expression::ObjectExpression(object) = value else {
        return Err(());
    };
    let mut result = None;
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return Err(());
        };
        if shared::property_key_name(&prop.key).ok_or(())? == key {
            result = Some(unwrap_ts_wrappers(shared::expression_value(
                &prop.value,
                &ctx.bindings,
            )));
        }
    }
    Ok(result)
}
