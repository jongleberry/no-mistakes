fn lower_assign_expr(
    assign: &oxc_ast::ast::AssignmentExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> ClientIr {
    let rhs = lower_expr_in_class(&assign.right, imports, bindings, types, class_ctx);
    match assign.operator {
        AssignmentOperator::Assign => rhs,
        AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr => {
            let lhs = lower_assign_target(&assign.left, imports, bindings, types, class_ctx);
            ClientIr::Coalesce(Box::new(lhs), Box::new(rhs))
        }
        AssignmentOperator::LogicalAnd => ClientIr::And(Box::new(rhs)),
        _ => ClientIr::Other,
    }
}

fn lower_assign_target(
    target: &AssignmentTarget<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> ClientIr {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => bindings
            .get(&id.span.start)
            .copied()
            .map_or(ClientIr::Other, ClientIr::Ident),
        AssignmentTarget::StaticMemberExpression(m) => {
            let name = m.property.name.as_str().to_owned();
            ClientIr::Member {
                obj: Box::new(lower_expr_in_class(&m.object, imports, bindings, types, class_ctx)),
                key_repr: Some(format!("lit:{name}")),
                key: Some(name),
                optional: m.optional,
            }
        }
        AssignmentTarget::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr_in_class(&m.object, imports, bindings, types, class_ctx)),
            key: static_member_key(&m.expression),
            key_repr: expr_key_repr(&m.expression, bindings),
            optional: m.optional,
        },
        AssignmentTarget::PrivateFieldExpression(p) => ClientIr::PrivateField {
            obj: Box::new(lower_expr_in_class(&p.object, imports, bindings, types, class_ctx)),
            name: format!("#{}", p.field.name.as_str()),
            optional: p.optional,
        },
        _ => ClientIr::Other,
    }
}
