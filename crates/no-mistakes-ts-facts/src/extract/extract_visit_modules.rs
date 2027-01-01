fn visit_import_declaration_with_scope(
    collector: &mut ImportCollector,
    import: &ImportDeclaration<'_>,
) {
    let (kind, mixed_type_and_value) = import_declaration_kind_and_mix(import);
    let side_effect_only = import
        .specifiers
        .as_ref()
        .is_none_or(|specifiers| specifiers.is_empty());
    collector.push_with_side_effect(
        crate::ast::js_literal(&import.source).as_ref(),
        kind,
        import.span.start as usize,
        ImportOperationFlags {
            side_effect_only,
            mixed_type_and_value,
            ..ImportOperationFlags::default()
        },
    );
    collector.record_imported_bindings(import);
}

fn visit_export_all_declaration_with_scope(
    collector: &mut ImportCollector,
    export: &ExportAllDeclaration<'_>,
) {
    let kind = if export.export_kind.is_type() {
        ImportKind::Type
    } else {
        ImportKind::Static
    };
    collector.push_reexport(
        crate::ast::js_literal(&export.source).as_ref(),
        kind,
        export.span.start as usize,
        false,
    );
    // `export * as namespace from` has one concrete exported name. Retain a
    // namespace marker rather than treating it as a transparent star source:
    // a later named import of that name may call one member of its source.
    if !export.export_kind.is_type() {
        if let Some(exported) = export.exported.as_ref().and_then(module_export_name_name) {
            let specifier = crate::ast::js_literal(&export.source);
            collector.note_sourced_export_offset(
                specifier.as_ref(),
                "*",
                exported.as_ref(),
                export.span.start,
            );
            collector.call_export_bindings.push(ExportedBinding {
                specifier: Some(specifier.into_owned()),
                // `*` cannot be an ECMAScript export name. It distinguishes
                // the namespace object from a normal named re-export.
                local: "*".to_string(),
                exported: exported.to_string(),
            });
        } else {
            collector
                .star_reexport_specifiers
                .push(crate::ast::js_literal(&export.source).into_owned());
        }
    }
}

fn visit_import_expression_with_scope(
    collector: &mut ImportCollector,
    import: &ImportExpression<'_>,
) {
    if let Some(specifier) = static_import_specifier(&import.source) {
        collector
            .namespace
            .facts
            .literal_import_spans
            .push((import.span.start, specifier.clone(), ImportKind::Dynamic));
        collector.push(&specifier, ImportKind::Dynamic, import.span.start as usize);
    } else {
        collector.push_computed(
            &computed_import_specifier(&import.source),
            ImportKind::Dynamic,
            import.span.start as usize,
        );
    }
    walk::walk_import_expression(collector, import);
}

fn record_runtime_require_import(
    collector: &mut ImportCollector,
    call: &CallExpression<'_>,
    kind: ImportKind,
    base: Option<RequireBase>,
) {
    let Some(first) = call.arguments.first() else {
        return;
    };
    let expression = first.as_expression();
    if let Some(specifier) = expression.and_then(static_import_specifier) {
        collector
            .namespace
            .facts
            .literal_import_spans
            .push((call.span.start, specifier.clone(), kind));
        if kind == ImportKind::RequireResolve {
            collector.namespace.facts.literal_require_resolve_offsets.push(call.span.start);
        }
        // A created-require binding keeps the call site, so loader rules still
        // name that callee. The literal span is the specifier fact.
        if let Some(base) = &base {
            let relative = specifier.starts_with("./") || specifier.starts_with("../");
            let here = matches!(base, RequireBase::Module) && !specifier.starts_with('#');
            if (relative || here) && !specifier.is_empty() && collector.keeps_import(kind) {
                let site = collector.import_site(
                    &specifier, kind, call.span.start as usize, ImportOperationFlags::default(),
                );
                let field = collector.deferred_field_owner.is_some();
                collector.namespace.facts.created_loads.push((site, base.clone(), field, call.span.start));
            }
        }
        if base.is_none() {
            if collector.collect_value_flow
                && kind == ImportKind::Require
                && collector.function_stack.is_empty()
                && collector.current_function_id().is_none()
                && !collector.conditional_execution
                && !collector.receiver_write_is_conditional
                && collector.repeat_depth == 0
                && collector
                    .unreachable_value_binding_after
                    .is_none_or(|cutoff| call.span.start < cutoff)
            {
                collector.value_flow.callbacks.top_level_runtime_loads.push((
                    specifier.clone(),
                    ImportKind::Require,
                    call.span.end,
                ));
            }
            collector.push(&specifier, kind, call.span.start as usize);
        } else if kind == ImportKind::Require {
            if let Some(base) = base.filter(|_| specifier.starts_with('#')) {
                collector.namespace.facts.created_require_redirects.push((specifier.clone(), base));
            }
            collector.namespace.facts.created_require_specifiers.push(specifier);
        }
        return;
    }
    if base.is_none() {
        let specifier = expression.map_or_else(
            || "<computed>".to_string(),
            computed_import_specifier,
        );
        collector.push_computed(&specifier, kind, call.span.start as usize);
    } else {
        let facts = &mut collector.namespace.facts;
        facts.incomplete_created_require_target = true;
        facts.computed_created_require |= kind == ImportKind::Require;
    }
}

fn computed_import_specifier(expr: &Expression<'_>) -> String {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(ident) => ident.name.to_string(),
        Expression::TemplateLiteral(template) => {
            let mut specifier = String::new();
            for (i, quasi) in template.quasis.iter().enumerate() {
                specifier.push_str(crate::ast::template_quasi_text(quasi).as_ref());
                if i < template.expressions.len() {
                    specifier.push_str("${}");
                }
            }
            if specifier.is_empty() {
                "<computed>".to_string()
            } else {
                specifier
            }
        }
        _ => "<computed>".to_string(),
    }
}

fn visit_ts_import_type_with_scope(collector: &mut ImportCollector, import: &TSImportType<'_>) {
    let specifier = crate::ast::js_literal(&import.source);
    // `typeof import("./mod")` is a type node. Its keyword is still the
    // offset a direct `import()` scan uses.
    collector
        .namespace
        .facts
        .literal_import_spans
        .push((import.span.start, specifier.clone().into_owned(), ImportKind::Type));
    let index = collector.imports.len();
    collector.push(specifier.as_ref(), ImportKind::Type, import.span.start as usize);
    if collector.imports.len() > index {
        if let Some(name) = crate::module_facts::qualifier_root(import) {
            collector.namespace.facts.type_qualifiers.insert(index, name);
        }
    }
    walk::walk_ts_import_type(collector, import);
}
include!("extract_import_meta_glob_facts.rs");
include!("extract_import_meta_glob.rs");
include!("extract_import_meta_glob_options.rs");
