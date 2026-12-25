fn process_export_named_declaration(
    export: &ExportNamedDeclaration<'_>,
    source: &str,
    local_types: &LocalTypes,
    out: &mut FileSymbols,
) {
    let line = byte_offset_to_line(source, export.span.start as usize);
    let export_is_type = export.export_kind.is_type();

    // Specifier exports without source: `export { a, b }` (local re-bindings)
    for spec in &export.specifiers {
        let name = no_mistakes_ts_facts::ast::module_export_name(&spec.exported).into_owned();
        let local = no_mistakes_ts_facts::ast::module_export_name(&spec.local).into_owned();
        let says_type = export_is_type || spec.export_kind.is_type();
        let type_kind = local_types.beside_value(&local).filter(|_| !says_type);
        let is_type_only = says_type || local_types.is_only_type(&local);
        let export = Export {
            local: (local != name).then_some(local),
            name,
            kind: ExportKind::Const,
            line,
            is_type_only,
            is_require: false,
        };
        // As for `export const X; export type X`: one entry for the value, one for the type.
        let type_side = type_kind.map(|kind| Export {
            kind: kind.clone(),
            is_type_only: true,
            ..export.clone()
        });
        out.exports.push(export);
        out.exports.extend(type_side);
    }
}

fn process_export_declaration(export: &ExportDeclaration<'_>, source: &str, out: &mut FileSymbols) {
    let line = byte_offset_to_line(source, export.span.start as usize);
    match &export.declaration {
        Declaration::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                let name = id.name.as_str();
                if !out
                    .exports
                    .iter()
                    .any(|existing| existing.kind == ExportKind::Function && existing.name == name)
                {
                    push_export_if_named(out, Some(name), ExportKind::Function, line, false);
                }
            }
        }
        Declaration::ClassDeclaration(cls) => {
            push_export_if_named(
                out,
                cls.id.as_ref().map(|id| id.name.as_str()),
                ExportKind::Class,
                line,
                false,
            );
        }
        Declaration::VariableDeclaration(var) => {
            let kind = match var.kind {
                VariableDeclarationKind::Const
                | VariableDeclarationKind::Using
                | VariableDeclarationKind::AwaitUsing => ExportKind::Const,
                VariableDeclarationKind::Let => ExportKind::Let,
                VariableDeclarationKind::Var => ExportKind::Var,
            };
            for decl in &var.declarations {
                collect_binding_names(&decl.id, kind.clone(), line, false, out);
            }
        }
        Declaration::TSTypeAliasDeclaration(ta) => {
            out.exports.push(Export {
                name: ta.id.name.as_str().to_string(),
                local: None,
                kind: ExportKind::TypeAlias,
                line,
                is_type_only: true,
                is_require: false,
            });
        }
        Declaration::TSInterfaceDeclaration(iface) => {
            out.exports.push(Export {
                name: iface.id.name.as_str().to_string(),
                local: None,
                kind: ExportKind::Interface,
                line,
                is_type_only: true,
                is_require: false,
            });
        }
        Declaration::TSEnumDeclaration(en) => {
            out.exports.push(Export {
                name: en.id.name.as_str().to_string(),
                local: None,
                kind: ExportKind::Enum,
                line,
                is_type_only: false,
                is_require: false,
            });
        }
        Declaration::TSNamespaceDeclaration(namespace) => {
            let name = namespace.id.name.as_str();
            if !out
                .exports
                .iter()
                .any(|existing| existing.name == name && !existing.is_type_only)
            {
                out.exports.push(Export {
                    name: name.to_string(),
                    local: None,
                    kind: ExportKind::Const,
                    line,
                    is_type_only: false,
                    is_require: false,
                });
            }
        }
        Declaration::TSImportEqualsDeclaration(decl) => {
            process_ts_import_equals(decl, source, true, out);
        }
        _ => {}
    }
}

fn process_export_from_declaration(
    export: &ExportFromDeclaration<'_>,
    source: &str,
    out: &mut FileSymbols,
) {
    let line = byte_offset_to_line(source, export.span.start as usize);
    let source_str = no_mistakes_ts_facts::ast::js_literal(&export.source).into_owned();
    for spec in &export.specifiers {
        let imported = no_mistakes_ts_facts::ast::module_export_name(&spec.local).into_owned();
        let name = no_mistakes_ts_facts::ast::module_export_name(&spec.exported).into_owned();
        out.exports.push(Export {
            name,
            local: None,
            kind: ExportKind::ReExport {
                source: source_str.clone(),
                imported,
            },
            line,
            is_type_only: export.export_kind.is_type() || spec.export_kind.is_type(),
            is_require: false,
        });
    }
}
