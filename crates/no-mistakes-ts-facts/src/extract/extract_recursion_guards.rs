fn extract_guards_from_expr(
    expr: &Expression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
    negated: bool,
    out: &mut Vec<ParamGuard>,
) {
    let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
    match expr {
        Expression::UnaryExpression(unary)
            if unary.operator == oxc_ast::ast::UnaryOperator::LogicalNot =>
        {
            extract_guards_from_expr(&unary.argument, params, reassigned, !negated, out);
        }
        Expression::LogicalExpression(logical) => match (logical.operator, negated) {
            (oxc_ast::ast::LogicalOperator::And, false)
            | (oxc_ast::ast::LogicalOperator::Or, true) => {
                extract_guards_from_expr(&logical.left, params, reassigned, negated, out);
                extract_guards_from_expr(&logical.right, params, reassigned, negated, out);
            }
            _ => out.push(ParamGuard::unknown()),
        },
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            if let Some((param_index, prop)) = param_ref(expr, params, reassigned) {
                let kind = if negated {
                    ParamGuardKind::Falsy
                } else {
                    ParamGuardKind::Truthy
                };
                out.push(ParamGuard {
                    param_index,
                    prop,
                    kind,
                });
            }
        }
        Expression::BinaryExpression(binary) => {
            if let Some(guard) = extract_binary_guard(binary, params, reassigned, negated) {
                out.push(guard);
            }
        }
        _ => {}
    }
}

fn param_ref(
    expr: &Expression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<(usize, Option<String>)> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) if !reassigned.contains(id.name.as_str()) => {
            params.get(id.name.as_str()).copied().map(|i| (i, None))
        }
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(obj) =
                crate::syntax_helpers::unwrap_ts_wrappers(&member.object)
            else {
                return None;
            };
            if reassigned.contains(obj.name.as_str()) {
                return None;
            }
            let &param_index = params.get(obj.name.as_str())?;
            Some((param_index, Some(member.property.name.to_string())))
        }
        _ => None,
    }
}

fn literal_val(expr: &Expression<'_>) -> Option<LiteralVal> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::BooleanLiteral(lit) => Some(LiteralVal::Bool(lit.value)),
        Expression::NumericLiteral(lit) if lit.value.is_finite() => {
            Some(LiteralVal::num(lit.value))
        }
        Expression::StringLiteral(lit) => lit.value.as_str().map(|s| LiteralVal::Str(s.to_owned())),
        Expression::NullLiteral(_) => Some(LiteralVal::Null),
        Expression::Identifier(id) if id.name == "undefined" => Some(LiteralVal::Undefined),
        Expression::UnaryExpression(u)
            if u.operator == oxc_ast::ast::UnaryOperator::UnaryNegation =>
        {
            match crate::syntax_helpers::unwrap_ts_wrappers(&u.argument) {
                Expression::NumericLiteral(lit) if lit.value.is_finite() => {
                    Some(LiteralVal::num(-lit.value))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn extract_binary_operands(
    binary: &BinaryExpression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<((usize, Option<String>), LiteralVal, bool)> {
    if let (Some(p), Some(l)) = (
        param_ref(&binary.left, params, reassigned),
        literal_val(&binary.right),
    ) {
        return Some((p, l, false));
    }
    if let (Some(l), Some(p)) = (
        literal_val(&binary.left),
        param_ref(&binary.right, params, reassigned),
    ) {
        return Some((p, l, true));
    }
    None
}

fn equality_guard_kind(
    op: BinaryOperator,
    lit: LiteralVal,
    negated: bool,
) -> Option<ParamGuardKind> {
    let (is_eq, is_loose) = match op {
        BinaryOperator::StrictEquality => (true, false),
        BinaryOperator::StrictInequality => (false, false),
        BinaryOperator::Equality => (true, true),
        BinaryOperator::Inequality => (false, true),
        _ => return None,
    };
    let effective_eq = is_eq ^ negated;
    if is_loose && matches!(lit, LiteralVal::Null | LiteralVal::Undefined) {
        return Some(if effective_eq {
            ParamGuardKind::Nullish
        } else {
            ParamGuardKind::NonNullish
        });
    }
    if is_loose {
        return Some(ParamGuardKind::Unknown);
    }
    Some(if effective_eq {
        ParamGuardKind::EqLiteral(lit)
    } else {
        ParamGuardKind::NeqLiteral(lit)
    })
}

fn ordered_guard_kind(
    op: BinaryOperator,
    lit: &LiteralVal,
    swapped: bool,
    negated: bool,
) -> Option<ParamGuardKind> {
    let (mut is_lt, mut is_eq) = match op {
        BinaryOperator::LessThan => (true, false),
        BinaryOperator::LessEqualThan => (true, true),
        BinaryOperator::GreaterThan => (false, false),
        BinaryOperator::GreaterEqualThan => (false, true),
        _ => return None,
    };
    let n = lit.as_num()?;
    let bits = if n == 0.0 {
        0.0f64.to_bits()
    } else {
        n.to_bits()
    };
    if swapped {
        is_lt = !is_lt;
    }
    if negated {
        is_lt = !is_lt;
        is_eq = !is_eq;
    }
    Some(match (is_lt, is_eq) {
        (true, false) => ParamGuardKind::Lt(bits),
        (true, true) => ParamGuardKind::Lte(bits),
        (false, false) => ParamGuardKind::Gt(bits),
        (false, true) => ParamGuardKind::Gte(bits),
    })
}

fn extract_binary_guard(
    binary: &BinaryExpression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
    negated: bool,
) -> Option<ParamGuard> {
    let (param, lit, swapped) = extract_binary_operands(binary, params, reassigned)?;
    let kind = ordered_guard_kind(binary.operator, &lit, swapped, negated)
        .or_else(|| equality_guard_kind(binary.operator, lit, negated))?;
    Some(ParamGuard {
        param_index: param.0,
        prop: param.1,
        kind,
    })
}
