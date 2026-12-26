fn import_meta_member(expr: &Expression<'_>, property: &str) -> bool {
    matches!(expr.get_inner_expression(), Expression::StaticMemberExpression(member)
        if member.property.name == property
            && matches!(member.object.get_inner_expression(), Expression::ImportMeta(_)))
}

fn module_url(expr: &Expression<'_>) -> bool {
    import_meta_member(expr, "url")
}

fn module_file_reference(expr: &Expression<'_>) -> bool {
    import_meta_member(expr, "url") || import_meta_member(expr, "filename")
}

fn require_base(collector: &ImportCollector, call: &CallExpression<'_>) -> RequireBase {
    let Some(expr) = call.arguments.first().and_then(Argument::as_expression) else {
        return RequireBase::Unknown;
    };
    if module_file_reference(expr)
        || matches!(expr.get_inner_expression(), Expression::Identifier(id)
            if id.name == "__filename" && collector.callee_binding_scope("__filename").is_none())
    {
        return RequireBase::Module;
    }
    if let Expression::NewExpression(new) = expr.get_inner_expression() {
        if matches!(new.callee.get_inner_expression(), Expression::Identifier(id) if id.name == "URL")
            && collector.callee_binding_scope("URL").is_none()
            && new.arguments.get(1).and_then(Argument::as_expression).is_some_and(module_url)
        {
            return new.arguments.first()
                .and_then(Argument::as_expression)
                .and_then(static_import_specifier)
                .map_or(RequireBase::Unknown, RequireBase::RelativeUrl);
        }
    }
    static_import_specifier(expr).map_or(RequireBase::Unknown, RequireBase::Literal)
}
