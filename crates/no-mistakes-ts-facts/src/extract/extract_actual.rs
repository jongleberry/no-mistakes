fn note_actual_loader(
    collector: &mut ImportCollector,
    import: &ImportDeclaration<'_>,
    specifier: &oxc_ast::ast::ImportSpecifier<'_>,
) {
    let kind = match (
        crate::ast::js_literal(&import.source).as_ref(),
        crate::ast::module_export_name(&specifier.imported).as_ref(),
    ) {
        ("vitest", "vi" | "vitest") => ImportKind::Dynamic,
        ("@jest/globals", "jest") => ImportKind::Require,
        _ => return,
    };
    collector
        .actual_loaders
        .insert(specifier.local.name.to_string(), kind);
}

fn record_actual_load(collector: &mut ImportCollector, call: &CallExpression<'_>) {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return;
    };
    let kind = match member.property.name.as_str() {
        "importActual" => ImportKind::Dynamic,
        "requireActual" => ImportKind::Require,
        _ => return,
    };
    let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
        return;
    };
    let name = receiver.name.as_str();
    if collector.callee_binding_scope(name).is_some() || !collector.keeps_import(kind) {
        return;
    }
    // Named test imports may be renamed. Unbound runner globals use their
    // canonical names, but a different import with the same name is unrelated.
    let matches = if collector.predeclared_imported_bindings.contains(name) {
        collector.actual_loaders.get(name) == Some(&kind)
    } else {
        matches!(
            (kind, name),
            (ImportKind::Dynamic, "vi" | "vitest") | (ImportKind::Require, "jest")
        )
    };
    if !matches {
        return;
    }
    let Some(specifier) = call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .and_then(static_import_specifier)
        .filter(|s| !s.is_empty())
    else {
        return;
    };
    collector
        .namespace
        .facts
        .loader_reads
        .push((collector.imports.len(), call.span.start));
    collector.push(&specifier, kind, call.span.start as usize);
}
