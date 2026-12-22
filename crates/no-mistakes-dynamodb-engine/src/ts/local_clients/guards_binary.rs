fn expr_guard_key(
    expr: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> Option<String> {
    match unwrap_keep_non_null(expr) {
        Expression::Identifier(id) => Some(id.name.as_str().to_owned()),
        Expression::StaticMemberExpression(m) => {
            let name = m.property.name.as_str();
            match unwrap_keep_non_null(&m.object) {
                Expression::ThisExpression(_) => {
                    let (span, is_static) = class_ctx?;
                    Some(format!("\0field:{span}:{is_static}:{name}"))
                }
                Expression::Identifier(id) => {
                    let bid = *bindings.get(&id.span.start)?;
                    Some(format!("\0obj:{bid}:lit:{name}"))
                }
                _ => None,
            }
        }
        Expression::ComputedMemberExpression(m) => {
            let kr = expr_key_repr(&m.expression, bindings)?;
            match unwrap_keep_non_null(&m.object) {
                Expression::Identifier(id) => {
                    let bid = *bindings.get(&id.span.start)?;
                    Some(format!("\0obj:{bid}:{kr}"))
                }
                _ => None,
            }
        }
        Expression::PrivateFieldExpression(p) => {
            let name = format!("#{}", p.field.name.as_str());
            match unwrap_keep_non_null(&p.object) {
                Expression::ThisExpression(_) => {
                    let (span, is_static) = class_ctx?;
                    Some(format!("\0field:{span}:{is_static}:{name}"))
                }
                Expression::Identifier(id) => {
                    let bid = *bindings.get(&id.span.start)?;
                    Some(format!("\0cfield:{bid}:{name}"))
                }
                _ => None,
            }
        }
        Expression::CallExpression(call) if call.arguments.len() == 1 => {
            let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else {
                return None;
            };
            if m.property.name != "has" {
                return None;
            }
            let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) else {
                return None;
            };
            let map = *bindings.get(&pool.span.start)?;
            let arg = call.arguments.first()?.as_expression()?;
            let kr = expr_key_repr(arg, bindings)?;
            Some(format!("\0map:{map}:{kr}"))
        }
        _ => None,
    }
}

fn pair_target(
    left: &Expression<'_>,
    right: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
    loose: bool,
    class_ctx: ClassCtx,
) -> Option<String> {
    let matches_absent = |e: &Expression<'_>| {
        if loose {
            is_absence_literal(e, bindings)
        } else {
            is_global_undefined(e, bindings)
        }
    };
    let other = if matches_absent(right) {
        left
    } else if matches_absent(left) {
        right
    } else {
        return None;
    };
    expr_guard_key(other, bindings, class_ctx)
}

fn typeof_guard(bin: &BinaryExpression<'_>) -> Option<ClientGuard> {
    use BinaryOperator::{Equality, Inequality, StrictEquality, StrictInequality};
    if !matches!(
        bin.operator,
        Equality | Inequality | StrictEquality | StrictInequality
    ) {
        return None;
    }
    let (target, lit) = match (
        unwrap_keep_non_null(&bin.left),
        unwrap_keep_non_null(&bin.right),
    ) {
        (Expression::UnaryExpression(u), Expression::StringLiteral(s))
            if u.operator == UnaryOperator::Typeof =>
        {
            (unwrap_keep_non_null(&u.argument), s.value.as_str())
        }
        (Expression::StringLiteral(s), Expression::UnaryExpression(u))
            if u.operator == UnaryOperator::Typeof =>
        {
            (unwrap_keep_non_null(&u.argument), s.value.as_str())
        }
        _ => return None,
    };
    let Expression::Identifier(id) = target else {
        return None;
    };
    let name = id.name.as_str().to_owned();
    let is_eq = matches!(bin.operator, Equality | StrictEquality);
    match (lit, is_eq) {
        (Some("undefined"), false) | (Some("object"), true) => Some(ClientGuard::from_true(name)),
        (Some("undefined"), true) => Some(ClientGuard::from_false(name)),
        _ => None,
    }
}
