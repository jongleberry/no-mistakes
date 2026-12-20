fn process_cjs_export_statement(
    expr_stmt: &oxc_ast::ast::ExpressionStatement<'_>,
    source: &str,
    shadowed: &ShadowedCjs,
    out: &mut FileSymbols,
    stubs: &mut HashSet<String>,
) {
    let mut current = expr_stmt.expression.get_inner_expression();
    while let Expression::AssignmentExpression(assign) = current {
        if assign.operator == AssignmentOperator::Assign {
            let rhs = innermost_rhs(&assign.right);
            let line = byte_offset_to_line(source, assign.span.start as usize);
            record_cjs_assignment(&assign.left, rhs, line, shadowed, out, stubs);
        }
        current = assign.right.get_inner_expression();
    }
}

fn innermost_rhs<'a>(expr: &'a Expression<'a>) -> &'a Expression<'a> {
    let mut current = expr.get_inner_expression();
    while let Expression::AssignmentExpression(assign) = current {
        if assign.operator != AssignmentOperator::Assign {
            break;
        }
        current = assign.right.get_inner_expression();
    }
    current
}

enum CjsExportTarget {
    ModuleRoot,
    Named(String),
}

fn classify_cjs_target(
    left: &AssignmentTarget<'_>,
    shadowed: &ShadowedCjs,
) -> Option<CjsExportTarget> {
    match left.as_simple_assignment_target()? {
        SimpleAssignmentTarget::StaticMemberExpression(member) => {
            classify_cjs_member(&member.object, member.property.name.as_str(), shadowed)
        }
        SimpleAssignmentTarget::ComputedMemberExpression(member) => {
            let prop = static_string_expr(&member.expression)?;
            classify_cjs_member(&member.object, &prop, shadowed)
        }
        _ => None,
    }
}

fn classify_cjs_member(
    object: &Expression<'_>,
    prop: &str,
    shadowed: &ShadowedCjs,
) -> Option<CjsExportTarget> {
    match object.get_inner_expression() {
        Expression::Identifier(id) if id.name == "module" && !shadowed.module && prop == "exports" => {
            Some(CjsExportTarget::ModuleRoot)
        }
        Expression::Identifier(id) if id.name == "exports" && !shadowed.exports => {
            (prop != "__esModule").then(|| CjsExportTarget::Named(prop.to_string()))
        }
        Expression::StaticMemberExpression(inner)
            if matches!(inner.object.get_inner_expression(), Expression::Identifier(id) if id.name == "module")
                && inner.property.name == "exports"
                && !shadowed.module =>
        {
            (prop != "__esModule").then(|| CjsExportTarget::Named(prop.to_string()))
        }
        _ => None,
    }
}

fn record_cjs_assignment(
    left: &AssignmentTarget<'_>,
    rhs: &Expression<'_>,
    line: u32,
    shadowed: &ShadowedCjs,
    out: &mut FileSymbols,
    stubs: &mut HashSet<String>,
) {
    let Some(target) = classify_cjs_target(left, shadowed) else {
        return;
    };
    match target {
        CjsExportTarget::ModuleRoot => record_module_exports(rhs, line, shadowed, out),
        CjsExportTarget::Named(name) => record_named_cjs_export(name, rhs, line, shadowed, out, stubs),
    }
}

fn record_module_exports(
    rhs: &Expression<'_>,
    line: u32,
    shadowed: &ShadowedCjs,
    out: &mut FileSymbols,
) {
    if !shadowed.require {
        if let Some(spec) = require_call_specifier(rhs) {
            out.exports.push(Export {
                name: "*".to_string(),
                local: None,
                kind: ExportKind::ReExport {
                    source: spec,
                    imported: "*".to_string(),
                },
                line,
                is_type_only: false,
                is_require: true,
            });
            return;
        }
    }
    if let Expression::ObjectExpression(obj) = rhs {
        if push_object_exports(obj, line, shadowed, out) {
            return;
        }
    }
    push_default_export_dedup(out, default_expr_name(rhs), line, false);
}

fn cjs_value_export(name: &str, val: &Expression<'_>, shadowed: &ShadowedCjs) -> (ExportKind, Option<String>) {
    if !shadowed.require {
        if let Some((spec, imported)) = require_member_source(val) {
            return (
                ExportKind::ReExport {
                    source: spec,
                    imported,
                },
                None,
            );
        }
    }
    (expr_export_kind(val), aliased_local(name, val))
}

fn push_object_exports(
    obj: &oxc_ast::ast::ObjectExpression<'_>,
    line: u32,
    shadowed: &ShadowedCjs,
    out: &mut FileSymbols,
) -> bool {
    let mut emitted = false;
    for prop in &obj.properties {
        let (name, kind, local) = match prop {
            ObjectPropertyKind::MethodProperty(prop) => {
                let Some(name) = property_key_name(&prop.key) else { continue };
                (name, ExportKind::Function, None)
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(name) = property_key_name(&prop.key) else { continue };
                let (kind, local) = cjs_value_export(&name, prop.value.get_inner_expression(), shadowed);
                (name, kind, local)
            }
            ObjectPropertyKind::SpreadProperty(_) => continue,
        };
        if name == "__esModule" {
            continue;
        }
        if !out.exports.iter().any(|existing| existing.name == name && !existing.is_type_only) {
            let is_require = matches!(kind, ExportKind::ReExport { .. });
            out.exports.push(Export { name, local, kind, line, is_type_only: false, is_require });
            emitted = true;
        }
    }
    emitted
}

fn record_named_cjs_export(
    name: String,
    rhs: &Expression<'_>,
    line: u32,
    shadowed: &ShadowedCjs,
    out: &mut FileSymbols,
    stubs: &mut HashSet<String>,
) {
    let is_stub = is_void_zero(rhs);
    let (kind, local) = cjs_value_export(&name, rhs, shadowed);
    let is_require = matches!(kind, ExportKind::ReExport { .. });
    if let Some(existing) = out
        .exports
        .iter_mut()
        .find(|existing| existing.name == name && !existing.is_type_only)
    {
        if stubs.contains(&name) && !is_stub {
            existing.local = local;
            existing.kind = kind;
            existing.line = line;
            existing.is_require = is_require;
            stubs.remove(&name);
        }
        return;
    }
    if is_stub {
        stubs.insert(name.clone());
    }
    out.exports.push(Export { name, local, kind, line, is_type_only: false, is_require });
}
