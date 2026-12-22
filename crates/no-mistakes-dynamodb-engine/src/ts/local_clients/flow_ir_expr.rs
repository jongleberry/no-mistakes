fn lower_expr_stmt(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
    out: &mut Vec<FlowStmt>,
) {
    match unwrap_keep_non_null(expr) {
        Expression::AssignmentExpression(assign) => {
            lower_assign_stmt(assign, imports, bindings, types, class_ctx, out);
        }
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else {
                return;
            };
            let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) else {
                return;
            };
            let Some(&map) = bindings.get(&pool.span.start) else {
                return;
            };
            match m.property.name.as_str() {
                "set" if call.arguments.len() == 2 => {
                    let key_repr = call
                        .arguments
                        .first()
                        .and_then(|a| a.as_expression())
                        .and_then(|e| expr_key_repr(e, bindings));
                    let value = call
                        .arguments
                        .get(1)
                        .and_then(|a| a.as_expression())
                        .map_or(ClientIr::Other, |e| {
                            lower_expr_in_class(e, imports, bindings, types, class_ctx)
                        });
                    out.push(FlowStmt::MapSet {
                        map,
                        key_repr,
                        value,
                    });
                }
                "delete" | "clear" => out.push(FlowStmt::MapInvalidate(map)),
                _ => {}
            }
        }
        _ => {}
    }
}

fn lower_assign_stmt(
    assign: &AssignmentExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
    out: &mut Vec<FlowStmt>,
) {
    let op = match assign.operator {
        AssignmentOperator::Assign => FlowAssignOp::Assign,
        AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr => {
            FlowAssignOp::Coalesce
        }
        _ => FlowAssignOp::Other,
    };
    let rhs = lower_expr_in_class(&assign.right, imports, bindings, types, class_ctx);
    if let Some(key) = assign_target_flow_key(&assign.left, bindings, class_ctx) {
        out.push(FlowStmt::Assign { key, op, rhs });
    }
}
