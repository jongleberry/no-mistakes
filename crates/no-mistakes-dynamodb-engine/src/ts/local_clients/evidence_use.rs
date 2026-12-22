fn extract_callback_pair_values(
    cb: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> Vec<ClientIr> {
    match unwrap_keep_non_null(cb) {
        Expression::ArrowFunctionExpression(f) => {
            if let Some(expr) = f.body.as_expression() {
                pair_value_expr(expr)
                    .map(|val| lower_expr(val, imports, bindings, types))
                    .into_iter()
                    .collect()
            } else if let Some(body) = f.body.as_function_body() {
                collect_fn_return_pair_values(body, imports, bindings, types)
            } else {
                Vec::new()
            }
        }
        Expression::FunctionExpression(f) => f
            .body
            .as_deref()
            .map_or_else(Vec::new, |b| {
                collect_fn_return_pair_values(b, imports, bindings, types)
            }),
        _ => Vec::new(),
    }
}

struct PairReturnCollector<'a> {
    imports: &'a TsDynamoImports,
    bindings: &'a FxHashMap<u32, u32>,
    types: &'a TypeIndex<'a>,
    out: Vec<ClientIr>,
}

impl<'a> Visit<'a> for PairReturnCollector<'_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_object_method_property(&mut self, _: &ObjectMethodProperty<'a>) {}

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if let Some(val) = ret.argument.as_ref().and_then(pair_value_expr) {
            self.out
                .push(lower_expr(val, self.imports, self.bindings, self.types));
        }
    }
}

fn collect_fn_return_pair_values(
    body: &FunctionBody<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> Vec<ClientIr> {
    let mut finder = PairReturnCollector {
        imports,
        bindings,
        types,
        out: Vec::new(),
    };
    finder.visit_function_body(body);
    finder.out
}

pub(super) fn unwrap_expr_keep_non_null_deep<'s, 'a>(
    mut expr: &'s Expression<'a>,
) -> &'s Expression<'a> {
    for _ in 0..8 {
        match expr {
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSTypeAssertion(t) => expr = &t.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            _ => break,
        }
    }
    expr
}

pub(super) fn extract_use_target(
    expr: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
) -> ClientUseTarget {
    let mut cur = expr;
    for _ in 0..8 {
        match cur {
            Expression::ParenthesizedExpression(p) => cur = &p.expression,
            Expression::TSAsExpression(a) => cur = &a.expression,
            Expression::TSSatisfiesExpression(s) => cur = &s.expression,
            Expression::TSTypeAssertion(t) => cur = &t.expression,
            Expression::TSNonNullExpression(n) => cur = &n.expression,
            Expression::AwaitExpression(a) => cur = &a.argument,
            Expression::ChainExpression(c) => {
                if let ChainElement::CallExpression(call) = &c.expression {
                    return extract_call_use_target(call, bindings);
                }
                return ClientUseTarget::None;
            }
            _ => break,
        }
    }
    match cur {
        Expression::Identifier(id) => bindings
            .get(&id.span.start)
            .copied()
            .map_or(ClientUseTarget::None, ClientUseTarget::Binding),
        Expression::CallExpression(call) => extract_call_use_target(call, bindings),
        _ => ClientUseTarget::None,
    }
}

fn extract_call_use_target(
    call: &CallExpression<'_>,
    bindings: &FxHashMap<u32, u32>,
) -> ClientUseTarget {
    let callee = unwrap_expr_keep_non_null_deep(&call.callee);
    if let Expression::StaticMemberExpression(m) = callee {
        if m.property.name == "get" {
            if let Expression::Identifier(pool) = unwrap_expr_keep_non_null_deep(&m.object) {
                if let Some(&bid) = bindings.get(&pool.span.start) {
                    return ClientUseTarget::Map(bid);
                }
            }
        }
        return ClientUseTarget::None;
    }
    if let Expression::Identifier(id) = callee {
        if let Some(&bid) = bindings.get(&id.span.start) {
            let args = call
                .arguments
                .iter()
                .map(|a| {
                    a.as_expression()
                        .map_or(ClientUseTarget::None, |e| extract_use_target(e, bindings))
                })
                .collect();
            return ClientUseTarget::Call { callee: bid, args };
        }
    }
    ClientUseTarget::None
}

pub(super) fn is_sdk_command_new(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> bool {
    let Expression::NewExpression(new) = unwrap_expr_keep_non_null_deep(expr) else {
        return false;
    };
    match unwrap_expr_keep_non_null_deep(&new.callee) {
        Expression::Identifier(id) => bindings
            .get(&id.span.start)
            .is_some_and(|b| imports.sdk_command_bindings.contains(b)),
        Expression::StaticMemberExpression(m) => {
            matches!(unwrap_expr_keep_non_null_deep(&m.object), Expression::Identifier(ns)
                if bindings.get(&ns.span.start).is_some_and(|b| imports.sdk_namespace_bindings.contains(b)))
                && map_command_symbol(m.property.name.as_str()).is_some()
        }
        _ => false,
    }
}
