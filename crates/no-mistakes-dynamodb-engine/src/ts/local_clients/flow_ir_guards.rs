fn assign_target_flow_key(
    target: &AssignmentTarget<'_>,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> Option<FlowKey> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => {
            bindings.get(&id.span.start).copied().map(FlowKey::Var)
        }
        AssignmentTarget::StaticMemberExpression(m) => {
            let name = m.property.name.as_str().to_owned();
            member_flow_key(&m.object, Some(format!("lit:{name}")), Some(name), bindings, class_ctx)
        }
        AssignmentTarget::ComputedMemberExpression(m) => {
            let key_repr = expr_key_repr(&m.expression, bindings);
            let prop = super::static_member_key(&m.expression);
            member_flow_key(&m.object, key_repr, prop, bindings, class_ctx)
        }
        AssignmentTarget::PrivateFieldExpression(p) => {
            let name = format!("#{}", p.field.name.as_str());
            private_field_flow_key(&p.object, name, bindings, class_ctx)
        }
        _ => None,
    }
}

fn member_flow_key(
    object: &Expression<'_>,
    key_repr: Option<String>,
    prop: Option<String>,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> Option<FlowKey> {
    match unwrap_keep_non_null(object) {
        Expression::ThisExpression(_) => {
            let (class_span, is_static) = class_ctx?;
            Some(FlowKey::ClassField { class_span, is_static, name: prop? })
        }
        Expression::Identifier(id) => {
            let bid = *bindings.get(&id.span.start)?;
            if let Some(name) = prop {
                // Resolved later as either ObjKey or ClassRefField depending on binding kind.
                let _ = key_repr;
                return Some(FlowKey::ObjKey(bid, format!("lit:{name}")));
            }
            Some(FlowKey::ObjKey(bid, key_repr?))
        }
        _ => None,
    }
}

fn private_field_flow_key(
    object: &Expression<'_>,
    name: String,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> Option<FlowKey> {
    match unwrap_keep_non_null(object) {
        Expression::ThisExpression(_) => {
            let (class_span, is_static) = class_ctx?;
            Some(FlowKey::ClassField { class_span, is_static, name })
        }
        Expression::Identifier(id) => {
            let class_bid = *bindings.get(&id.span.start)?;
            Some(FlowKey::ClassRefField { class_bid, name })
        }
        _ => None,
    }
}

fn expr_flow_key(
    expr: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> Option<FlowKey> {
    match unwrap_keep_non_null(expr) {
        Expression::Identifier(id) => bindings.get(&id.span.start).copied().map(FlowKey::Var),
        Expression::StaticMemberExpression(m) => {
            let name = m.property.name.as_str().to_owned();
            member_flow_key(&m.object, Some(format!("lit:{name}")), Some(name), bindings, class_ctx)
        }
        Expression::ComputedMemberExpression(m) => {
            let key_repr = expr_key_repr(&m.expression, bindings);
            let prop = super::static_member_key(&m.expression);
            member_flow_key(&m.object, key_repr, prop, bindings, class_ctx)
        }
        Expression::PrivateFieldExpression(p) => {
            let name = format!("#{}", p.field.name.as_str());
            private_field_flow_key(&p.object, name, bindings, class_ctx)
        }
        Expression::CallExpression(call) if call.arguments.len() == 1 => {
            let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else { return None };
            if m.property.name != "has" { return None; }
            let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) else { return None };
            let map = *bindings.get(&pool.span.start)?;
            let key_repr = expr_key_repr(call.arguments.first()?.as_expression()?, bindings)?;
            Some(FlowKey::MapKey(map, key_repr))
        }
        _ => None,
    }
}

fn union_keys(mut a: Vec<FlowKey>, b: Vec<FlowKey>) -> Vec<FlowKey> {
    for k in b {
        if !a.contains(&k) {
            a.push(k);
        }
    }
    a
}

fn intersect_keys(a: Vec<FlowKey>, b: &[FlowKey]) -> Vec<FlowKey> {
    a.into_iter().filter(|k| b.contains(k)).collect()
}

fn extract_flow_guard(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> (Vec<FlowKey>, Vec<FlowKey>) {
    match unwrap_keep_non_null(expr) {
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            let (t, f) = extract_flow_guard(&u.argument, imports, bindings, class_ctx);
            (f, t)
        }
        Expression::LogicalExpression(log) => {
            let (lt, lf) = extract_flow_guard(&log.left, imports, bindings, class_ctx);
            let (rt, rf) = extract_flow_guard(&log.right, imports, bindings, class_ctx);
            match log.operator {
                LogicalOperator::And => (union_keys(lt, rt), intersect_keys(lf, &rf)),
                LogicalOperator::Or => (intersect_keys(lt, &rt), union_keys(lf, rf)),
                LogicalOperator::Coalesce => (Vec::new(), Vec::new()),
            }
        }
        Expression::BinaryExpression(bin) => {
            extract_binary_flow_guard(bin, imports, bindings, class_ctx)
        }
        Expression::CallExpression(call)
            if call.arguments.len() == 1
                && matches!(unwrap_keep_non_null(&call.callee), Expression::Identifier(id)
                    if id.name == "Boolean" && is_global_id(id, bindings)) =>
        {
            let key = call
                .arguments
                .first()
                .and_then(|a| a.as_expression())
                .and_then(|e| expr_flow_key(e, bindings, class_ctx));
            (key.into_iter().collect(), Vec::new())
        }
        other => (
            expr_flow_key(other, bindings, class_ctx).into_iter().collect(),
            Vec::new(),
        ),
    }
}

fn extract_binary_flow_guard(
    bin: &BinaryExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> (Vec<FlowKey>, Vec<FlowKey>) {
    if bin.operator == BinaryOperator::Instanceof
        && is_sdk_client_class(&bin.right, imports, bindings)
    {
        return (
            expr_flow_key(&bin.left, bindings, class_ctx).into_iter().collect(),
            Vec::new(),
        );
    }
    let (allow_null, is_eq) = match bin.operator {
        BinaryOperator::StrictInequality => (false, false),
        BinaryOperator::StrictEquality => (false, true),
        BinaryOperator::Inequality => (true, false),
        BinaryOperator::Equality => (true, true),
        _ => return (Vec::new(), Vec::new()),
    };
    let is_abs = |e: &Expression<'_>| {
        if allow_null {
            is_absence_literal(e, bindings)
        } else {
            is_global_undefined(e, bindings)
        }
    };
    let key = if is_abs(&bin.right) {
        expr_flow_key(&bin.left, bindings, class_ctx)
    } else if is_abs(&bin.left) {
        expr_flow_key(&bin.right, bindings, class_ctx)
    } else {
        None
    };
    match (key, is_eq) {
        (Some(k), false) => (vec![k], Vec::new()),
        (Some(k), true) => (Vec::new(), vec![k]),
        (None, _) => (Vec::new(), Vec::new()),
    }
}
