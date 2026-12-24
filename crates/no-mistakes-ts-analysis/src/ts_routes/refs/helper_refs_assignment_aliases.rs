fn register_helper_assignment_alias(
    assignment: &oxc_ast::ast::AssignmentExpression<'_>,
    bindings: &mut RouteHelperBindings,
) {
    if assignment.operator != oxc_ast::ast::AssignmentOperator::Assign {
        return;
    }
    let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(ident) = &assignment.left else {
        return;
    };
    let target = helper_alias_target(&assignment.right, bindings);
    remove_shadowed_helper_name(ident.name.as_str(), bindings);
    if let Some(target) = target {
        insert_shared(&mut bindings.identifiers, ident.name.to_string());
        insert_shared_alias(&mut bindings.aliases, ident.name.to_string(), target);
    }
}
