fn literal_val(expr: &Expression<'_>) -> Option<LiteralVal> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::BooleanLiteral(lit) => Some(LiteralVal::Bool(lit.value)),
        Expression::NumericLiteral(lit) if lit.value.is_finite() => {
            Some(LiteralVal::num(lit.value))
        }
        Expression::StringLiteral(lit) => lit.value.as_str().map(|s| LiteralVal::Str(s.to_owned())),
        Expression::NullLiteral(_) => Some(LiteralVal::Null),
        _ => None,
    }
}

struct ParamGuard {
    index: usize,
    expected: Option<LiteralVal>,
    negate: bool,
}

fn plain_guard(test: &Expression<'_>, owner: &OwnerFrame) -> Option<ParamGuard> {
    use crate::syntax_helpers::unwrap_ts_wrappers as unwrap;
    let (param, expected, negate) = match unwrap(test) {
        Expression::UnaryExpression(u) if u.operator == oxc_ast::ast::UnaryOperator::LogicalNot => {
            (unwrap(&u.argument), None, true)
        }
        Expression::BinaryExpression(b) => {
            let negate = match b.operator {
                BinaryOperator::StrictEquality => false,
                BinaryOperator::StrictInequality => true,
                _ => return None,
            };
            (unwrap(&b.left), Some(literal_val(&b.right)?), negate)
        }
        other => (other, None, false),
    };
    let Expression::Identifier(id) = param else {
        return None;
    };
    let name = id.name.as_str();
    if owner.reassigned.contains(name) {
        return None;
    }
    Some(ParamGuard {
        index: *owner.params.get(name)?,
        expected,
        negate,
    })
}

fn retry(guards: &[Option<ParamGuard>], call: &CallExpression<'_>) -> Retry {
    let [Some(guard)] = guards else {
        return if guards.is_empty() {
            Retry::Unguarded
        } else {
            Retry::Unknown
        };
    };
    if call
        .arguments
        .iter()
        .take(guard.index + 1)
        .any(|a| matches!(a, Argument::SpreadElement(_)))
    {
        return Retry::Unknown;
    }
    let Some(value) = call
        .arguments
        .get(guard.index)
        .and_then(Argument::as_expression)
        .and_then(literal_val)
    else {
        return Retry::Unknown;
    };
    let passes = guard
        .expected
        .as_ref()
        .map_or_else(|| value.is_truthy(), |expected| expected == &value);
    if passes != guard.negate {
        Retry::Enabled
    } else {
        Retry::Disabled
    }
}
