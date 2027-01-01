fn negate_guard_kind(kind: ParamGuardKind) -> ParamGuardKind {
    match kind {
        ParamGuardKind::Falsy => ParamGuardKind::Truthy,
        ParamGuardKind::Truthy => ParamGuardKind::Falsy,
        ParamGuardKind::Nullish => ParamGuardKind::NonNullish,
        ParamGuardKind::NonNullish => ParamGuardKind::Nullish,
        ParamGuardKind::EqLiteral(lit) => ParamGuardKind::NeqLiteral(lit),
        ParamGuardKind::NeqLiteral(lit) => ParamGuardKind::EqLiteral(lit),
        ParamGuardKind::Lt(bits) => ParamGuardKind::Gte(bits),
        ParamGuardKind::Lte(bits) => ParamGuardKind::Gt(bits),
        ParamGuardKind::Gt(bits) => ParamGuardKind::Lte(bits),
        ParamGuardKind::Gte(bits) => ParamGuardKind::Lt(bits),
    }
}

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
            _ => {}
        },
        Expression::Identifier(id) => {
            if !reassigned.contains(id.name.as_str()) {
                if let Some(&param_index) = params.get(id.name.as_str()) {
                    let kind = if negated {
                        ParamGuardKind::Falsy
                    } else {
                        ParamGuardKind::Truthy
                    };
                    out.push(ParamGuard {
                        param_index,
                        prop: None,
                        kind,
                    });
                }
            }
        }
        Expression::StaticMemberExpression(member) => {
            if let Some((param_index, prop)) = param_member_ref(member, params, reassigned) {
                let kind = if negated {
                    ParamGuardKind::Falsy
                } else {
                    ParamGuardKind::Truthy
                };
                out.push(ParamGuard {
                    param_index,
                    prop: Some(prop),
                    kind,
                });
            }
        }
        Expression::BinaryExpression(binary) => {
            if let Some(mut guard) = extract_binary_guard(binary, params, reassigned) {
                if negated {
                    guard.kind = negate_guard_kind(guard.kind);
                }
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
            param_member_ref(member, params, reassigned).map(|(i, p)| (i, Some(p)))
        }
        _ => None,
    }
}

fn param_member_ref(
    member: &StaticMemberExpression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<(usize, String)> {
    let Expression::Identifier(obj) = crate::syntax_helpers::unwrap_ts_wrappers(&member.object)
    else {
        return None;
    };
    if reassigned.contains(obj.name.as_str()) {
        return None;
    }
    let &param_index = params.get(obj.name.as_str())?;
    Some((param_index, member.property.name.to_string()))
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
        Expression::UnaryExpression(u) if u.operator == oxc_ast::ast::UnaryOperator::UnaryNegation => {
            if let Expression::NumericLiteral(lit) =
                crate::syntax_helpers::unwrap_ts_wrappers(&u.argument)
            {
                lit.value.is_finite().then(|| LiteralVal::num(-lit.value))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn extract_binary_guard(
    binary: &BinaryExpression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<ParamGuard> {
    let (param, lit, swapped) = if let (Some(p), Some(l)) = (
        param_ref(&binary.left, params, reassigned),
        literal_val(&binary.right),
    ) {
        (p, l, false)
    } else if let (Some(l), Some(p)) = (
        literal_val(&binary.left),
        param_ref(&binary.right, params, reassigned),
    ) {
        (p, l, true)
    } else {
        return None;
    };
    let kind = match binary.operator {
        BinaryOperator::StrictEquality => ParamGuardKind::EqLiteral(lit),
        BinaryOperator::StrictInequality => ParamGuardKind::NeqLiteral(lit),
        BinaryOperator::Equality => match lit {
            LiteralVal::Null | LiteralVal::Undefined => ParamGuardKind::Nullish,
            other => ParamGuardKind::EqLiteral(other),
        },
        BinaryOperator::Inequality => match lit {
            LiteralVal::Null | LiteralVal::Undefined => ParamGuardKind::NonNullish,
            other => ParamGuardKind::NeqLiteral(other),
        },
        BinaryOperator::LessThan => {
            let n = lit.as_num()?;
            let bits = if n == 0.0 { 0.0f64.to_bits() } else { n.to_bits() };
            if swapped { ParamGuardKind::Gt(bits) } else { ParamGuardKind::Lt(bits) }
        }
        BinaryOperator::LessEqualThan => {
            let n = lit.as_num()?;
            let bits = if n == 0.0 { 0.0f64.to_bits() } else { n.to_bits() };
            if swapped { ParamGuardKind::Gte(bits) } else { ParamGuardKind::Lte(bits) }
        }
        BinaryOperator::GreaterThan => {
            let n = lit.as_num()?;
            let bits = if n == 0.0 { 0.0f64.to_bits() } else { n.to_bits() };
            if swapped { ParamGuardKind::Lt(bits) } else { ParamGuardKind::Gt(bits) }
        }
        BinaryOperator::GreaterEqualThan => {
            let n = lit.as_num()?;
            let bits = if n == 0.0 { 0.0f64.to_bits() } else { n.to_bits() };
            if swapped { ParamGuardKind::Lte(bits) } else { ParamGuardKind::Gte(bits) }
        }
        _ => return None,
    };
    Some(ParamGuard {
        param_index: param.0,
        prop: param.1,
        kind,
    })
}
