fn process_export_default_declaration(
    export: &ExportDefaultDeclaration<'_>,
    source: &str,
    local_types: &LocalTypes,
    out: &mut FileSymbols,
) {
    let line = byte_offset_to_line(source, export.span.start as usize);
    let is_type_only = matches!(
        &export.declaration,
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
    );
    let name = match &export.declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
            default_export_name(f.id.as_ref().map(|id| id.name.as_str()))
        }
        ExportDefaultDeclarationKind::ClassDeclaration(c) => {
            default_export_name(c.id.as_ref().map(|id| id.name.as_str()))
        }
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => i.id.name.as_str().to_string(),
        ExportDefaultDeclarationKind::Identifier(id) => id.name.as_str().to_string(),
        _ => "default".to_string(),
    };
    let index = out.exports.len();
    push_default_export_dedup(&mut out.exports, name, line, is_type_only);
    // Only an identifier publishes both meanings. A default declaration
    // publishes the function itself.
    if matches!(export.declaration, ExportDefaultDeclarationKind::Identifier(_)) {
        if let Some(value) = out.exports.get(index).filter(|e| local_types.functions.contains(&e.name)) {
            out.exports.push(Export { is_type_only: true, ..value.clone() });
        }
    }
}

fn process_ts_import_equals(
    decl: &TSImportEqualsDeclaration<'_>,
    source: &str,
    exported: bool,
    out: &mut FileSymbols,
) {
    let line = byte_offset_to_line(source, decl.span.start as usize);
    let local = decl.id.name.as_str().to_string();
    let is_type_only = decl.import_kind.is_type();
    let TSModuleReference::ExternalModuleReference(ext) = &decl.module_reference else {
        if exported {
            out.exports.push(Export {
                name: local,
                local: None,
                kind: ExportKind::Const,
                line,
                is_type_only,
                is_require: false,
            });
        }
        return;
    };
    let source_str = no_mistakes_ts_facts::ast::js_literal(&ext.expression).into_owned();
    out.imports.push(NamedImport {
        source: source_str.clone(),
        imported: "*".to_string(),
        local: local.clone(),
        line,
        is_type_only,
        is_require: true,
    });
    if exported {
        out.exports.push(Export {
            name: local,
            local: None,
            kind: ExportKind::ReExport {
                source: source_str,
                imported: "*".to_string(),
            },
            line,
            is_type_only,
            is_require: true,
        });
    }
}

fn process_ts_export_assignment(
    assign: &TSExportAssignment<'_>,
    source: &str,
    shadowed: &ShadowedCjs,
    cjs: &mut CjsExportState,
) {
    let line = byte_offset_to_line(source, assign.span.start as usize);
    let rhs = assign.expression.get_inner_expression();
    if let Expression::ObjectExpression(obj) = rhs {
        let outcome = push_object_exports(obj, line, shadowed, cjs);
        if outcome.emitted || outcome.unenumerable {
            return;
        }
    }
    push_default_export_dedup(&mut cjs.exports, default_expr_name(rhs), line, false);
}

fn process_export_all_declaration(
    export: &ExportAllDeclaration<'_>,
    source: &str,
    out: &mut FileSymbols,
) {
    let source_str = no_mistakes_ts_facts::ast::js_literal(&export.source).into_owned();
    let line = byte_offset_to_line(source, export.span.start as usize);
    out.exports.push(Export {
        name: export
            .exported
            .as_ref()
            .map(|name| no_mistakes_ts_facts::ast::module_export_name(name).into_owned())
            .unwrap_or_else(|| "*".to_string()),
        local: None,
        kind: ExportKind::ReExport {
            source: source_str,
            imported: "*".to_string(),
        },
        line,
        is_type_only: export.export_kind.is_type(),
        is_require: false,
    });
}

fn push_export_if_named(
    out: &mut FileSymbols,
    name: Option<&str>,
    kind: ExportKind,
    line: u32,
    is_type_only: bool,
) {
    if let Some(name) = name {
        out.exports.push(Export {
            name: name.to_string(),
            local: None,
            kind,
            line,
            is_type_only,
            is_require: false,
        });
    }
}

fn default_export_name(name: Option<&str>) -> String {
    name.unwrap_or("default").to_string()
}

fn collect_binding_names(
    pat: &BindingPattern,
    kind: ExportKind,
    line: u32,
    is_type_only: bool,
    out: &mut FileSymbols,
) {
    match pat {
        BindingPattern::BindingIdentifier(id) => {
            out.exports.push(Export {
                name: id.name.as_str().to_string(),
                local: None,
                kind,
                line,
                is_type_only,
                is_require: false,
            });
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                collect_binding_names(&prop.value, kind.clone(), line, is_type_only, out);
            }
            if let Some(rest) = &obj.rest {
                collect_binding_names(&rest.argument, kind, line, is_type_only, out);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                collect_binding_names(elem, kind.clone(), line, is_type_only, out);
            }
            if let Some(rest) = &arr.rest {
                collect_binding_names(&rest.argument, kind, line, is_type_only, out);
            }
        }
        BindingPattern::AssignmentPattern(ap) => {
            collect_binding_names(&ap.left, kind, line, is_type_only, out);
        }
    }
}
