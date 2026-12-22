fn pair_target(
    left: &Expression<'_>,
    right: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
    loose: bool,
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
    match unwrap_keep_non_null(other) {
        Expression::Identifier(id) => Some(id.name.as_str().to_owned()),
        _ => None,
    }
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
