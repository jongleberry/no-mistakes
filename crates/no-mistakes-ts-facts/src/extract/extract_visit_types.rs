fn visit_ts_type_alias_declaration_with_scope(
    collector: &mut ImportCollector,
    declaration: &TSTypeAliasDeclaration<'_>,
) {
    collector.record_bounded_type(declaration);
    if collector.collect_value_flow
        && collector.function_stack.is_empty()
        && collector.type_local_stack.len() == 1
        && declaration.type_parameters.is_none()
    {
        let shape = collector.annotation_shape(&declaration.type_annotation);
        collector
            .value_flow
            .type_shapes
            .entry(declaration.id.name.to_string())
            .and_modify(|existing| *existing = ValueType::Unknown)
            .or_insert(shape);
        if collector.export_depth > 0 {
            collector.value_flow.type_exports.push(ExportedBinding {
                specifier: None,
                local: declaration.id.name.to_string(),
                exported: declaration.id.name.to_string(),
            });
        }
    }
    if collector.function_stack.is_empty()
        && collector.is_exported_top_level_type_name(declaration.id.name.as_str())
    {
        visit_exported_type_alias_declaration(collector, declaration);
    } else if collector.function_stack.is_empty() {
        collector.add_type_binding_name(declaration.id.name.as_str());
        visit_type_alias_declaration_with_scope(collector, declaration, true);
        visit_type_alias_declaration_file_fallback(collector, declaration);
    } else {
        collector.add_type_binding_name(declaration.id.name.as_str());
        collector.add_type_parameter_names(declaration.type_parameters.as_deref());
        collector.visit_ts_type(&declaration.type_annotation);
    }
}

fn visit_ts_interface_declaration_with_scope(
    collector: &mut ImportCollector,
    declaration: &TSInterfaceDeclaration<'_>,
) {
    collector.note_interface_shape(declaration);
    if collector.function_stack.is_empty()
        && collector.is_exported_top_level_type_name(declaration.id.name.as_str())
    {
        visit_exported_interface_declaration(collector, declaration);
    } else if collector.function_stack.is_empty() {
        collector.add_type_binding_name(declaration.id.name.as_str());
        visit_interface_declaration_with_scope(collector, declaration, true);
        visit_interface_declaration_file_fallback(collector, declaration);
    } else {
        collector.add_type_binding_name(declaration.id.name.as_str());
        collector.add_type_parameter_names(declaration.type_parameters.as_deref());
        collector.visit_ts_interface_heritages(&declaration.extends);
        collector.visit_ts_interface_body(&declaration.body);
    }
}

fn visit_exported_type_alias_declaration(
    collector: &mut ImportCollector,
    declaration: &TSTypeAliasDeclaration<'_>,
) {
    let name = declaration.id.name.to_string();
    collector.exported_type_scopes.insert(name.clone());
    visit_type_alias_declaration_with_scope_name(collector, declaration, name, false);
}

fn visit_exported_interface_declaration(
    collector: &mut ImportCollector,
    declaration: &TSInterfaceDeclaration<'_>,
) {
    let name = declaration.id.name.to_string();
    collector.exported_type_scopes.insert(name.clone());
    visit_interface_declaration_with_scope_name(collector, declaration, name, false);
}

fn visit_type_alias_declaration_with_scope(
    collector: &mut ImportCollector,
    declaration: &TSTypeAliasDeclaration<'_>,
    suppress_imports: bool,
) {
    let name = declaration.id.name.to_string();
    visit_type_alias_declaration_with_scope_name(collector, declaration, name, suppress_imports);
}

fn visit_type_alias_declaration_with_scope_name(
    collector: &mut ImportCollector,
    declaration: &TSTypeAliasDeclaration<'_>,
    name: String,
    suppress_imports: bool,
) {
    visit_named_type_scope(
        collector,
        name,
        CallableId(declaration.span.start),
        declaration.type_parameters.as_deref(),
        suppress_imports,
        |collector| {
            collector.visit_ts_type(&declaration.type_annotation);
        },
    );
}

fn visit_type_alias_declaration_file_fallback(
    collector: &mut ImportCollector,
    declaration: &TSTypeAliasDeclaration<'_>,
) {
    push_top_level_type_scope(collector);
    collector.add_type_binding_name(declaration.id.name.as_str());
    collector.add_type_parameter_names(declaration.type_parameters.as_deref());
    visit_type_parameter_constraints(collector, declaration.type_parameters.as_deref());
    collector.visit_ts_type(&declaration.type_annotation);
    pop_top_level_type_scope(collector);
}

fn visit_interface_declaration_with_scope(
    collector: &mut ImportCollector,
    declaration: &TSInterfaceDeclaration<'_>,
    suppress_imports: bool,
) {
    let name = declaration.id.name.to_string();
    visit_interface_declaration_with_scope_name(collector, declaration, name, suppress_imports);
}

fn visit_interface_declaration_with_scope_name(
    collector: &mut ImportCollector,
    declaration: &TSInterfaceDeclaration<'_>,
    name: String,
    suppress_imports: bool,
) {
    visit_named_type_scope(
        collector,
        name,
        CallableId(declaration.span.start),
        declaration.type_parameters.as_deref(),
        suppress_imports,
        |collector| {
            collector.visit_ts_interface_heritages(&declaration.extends);
            collector.visit_ts_interface_body(&declaration.body);
        },
    );
}

fn visit_interface_declaration_file_fallback(
    collector: &mut ImportCollector,
    declaration: &TSInterfaceDeclaration<'_>,
) {
    push_top_level_type_scope(collector);
    collector.add_type_binding_name(declaration.id.name.as_str());
    collector.add_type_parameter_names(declaration.type_parameters.as_deref());
    visit_type_parameter_constraints(collector, declaration.type_parameters.as_deref());
    collector.visit_ts_interface_heritages(&declaration.extends);
    collector.visit_ts_interface_body(&declaration.body);
    pop_top_level_type_scope(collector);
}

fn visit_type_parameter_constraints(
    collector: &mut ImportCollector,
    params: Option<&TSTypeParameterDeclaration<'_>>,
) {
    let Some(params) = params else { return };
    for parameter in &params.params {
        collector.visit_ts_type_parameter(parameter);
    }
}

fn push_top_level_type_scope(collector: &mut ImportCollector) {
    collector.type_local_stack.push(fx_set());
    collector.type_parameter_stack.push(fx_set());
}

fn pop_top_level_type_scope(collector: &mut ImportCollector) {
    collector.type_local_stack.pop();
    collector.type_parameter_stack.pop();
}

fn visit_named_type_scope(
    collector: &mut ImportCollector,
    name: String,
    id: CallableId,
    params: Option<&TSTypeParameterDeclaration<'_>>,
    suppress_imports: bool,
    visit: impl FnOnce(&mut ImportCollector),
) {
    collector.push_function_scope(Some(name), id);
    collector.add_type_parameter_names(params);
    visit_type_parameter_constraints(collector, params);
    let saved_suppress_imports = collector.suppress_imports;
    collector.suppress_imports = suppress_imports;
    visit(collector);
    collector.suppress_imports = saved_suppress_imports;
    collector.pop_function_scope(true);
}
