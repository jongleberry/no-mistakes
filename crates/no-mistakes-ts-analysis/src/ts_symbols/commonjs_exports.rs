fn process_cjs_export_statement(
    expr_stmt: &oxc_ast::ast::ExpressionStatement<'_>,
    source: &str,
    shadowed: &ShadowedCjs,
    cjs: &mut CjsExportState,
) {
    let mut current = expr_stmt.expression.get_inner_expression();
    if let Expression::CallExpression(call) = current {
        if is_incomplete_cjs_call(call, shadowed, cjs.exports_detached) {
            cjs.mark_overwritten();
        }
        return;
    }
    let mut targets = Vec::new();
    while let Expression::AssignmentExpression(assign) = current {
        if assign.operator != AssignmentOperator::Assign {
            if targets_active_cjs(&assign.left, shadowed, cjs.exports_detached) {
                cjs.mark_overwritten();
            }
            return;
        }
        let line = byte_offset_to_line(source, assign.span.start as usize);
        match classify_cjs_target(&assign.left, shadowed) {
            Some(target) => targets.push((target, line)),
            None if is_unenumerable_cjs_target(&assign.left, shadowed, cjs.exports_detached) => {
                cjs.mark_overwritten();
            }
            None => {}
        }
        current = assign.right.get_inner_expression();
    }
    apply_cjs_assignment_chain(targets, current, shadowed, cjs);
}

fn apply_cjs_assignment_chain(
    targets: Vec<(CjsExportTarget, u32)>,
    rhs: &Expression<'_>,
    shadowed: &ShadowedCjs,
    cjs: &mut CjsExportState,
) {
    let module_root = targets
        .iter()
        .find_map(|(t, line)| matches!(t, CjsExportTarget::ModuleRoot).then_some(*line));
    let has_exports_root = targets
        .iter()
        .any(|(t, _)| matches!(t, CjsExportTarget::ExportsRoot));
    match (module_root, has_exports_root) {
        (Some(_), _) if is_unshadowed_ident(rhs, "exports", shadowed.exports) => {
            if cjs.exports_detached {
                cjs.exports.clear();
                cjs.stubs.clear();
                cjs.exports_detached = false;
                cjs.mark_overwritten();
            }
        }
        (Some(line), binds_exports) => {
            cjs.exports.clear();
            cjs.stubs.clear();
            cjs.exports_detached = !binds_exports;
            record_module_exports(rhs, line, shadowed, cjs);
        }
        (None, true) => {
            cjs.exports_detached = !is_unshadowed_module_exports(rhs, shadowed.module);
        }
        (None, false) => {}
    }
    for (target, line) in targets {
        match target {
            CjsExportTarget::ModuleNamed(name) => record_named_cjs_export(name, rhs, line, shadowed, cjs),
            CjsExportTarget::ExportsNamed(name) if !cjs.exports_detached => {
                record_named_cjs_export(name, rhs, line, shadowed, cjs);
            }
            _ => {}
        }
    }
}

fn record_module_exports(rhs: &Expression<'_>, line: u32, shadowed: &ShadowedCjs, cjs: &mut CjsExportState) {
    if !shadowed.require {
        if let Some(spec) = require_call_specifier(rhs) {
            cjs.exports.push(Export {
                name: "*".to_string(),
                local: None,
                kind: ExportKind::ReExport { source: spec, imported: "*".to_string() },
                line,
                is_type_only: false,
                is_require: true,
            });
            return;
        }
    }
    if let Expression::ObjectExpression(obj) = rhs {
        let outcome = push_object_exports(obj, line, shadowed, cjs);
        if outcome.emitted || outcome.unenumerable {
            return;
        }
    }
    push_default_export_dedup(&mut cjs.exports, default_expr_name(rhs), line, false);
}

fn cjs_value_export(name: &str, val: &Expression<'_>, shadowed: &ShadowedCjs) -> (ExportKind, Option<String>) {
    if !shadowed.require {
        if let Some((spec, imported)) = require_member_source(val) {
            return (ExportKind::ReExport { source: spec, imported }, None);
        }
    }
    (expr_export_kind(val), aliased_local(name, val))
}

fn push_object_exports(
    obj: &oxc_ast::ast::ObjectExpression<'_>,
    line: u32,
    shadowed: &ShadowedCjs,
    cjs: &mut CjsExportState,
) -> ObjectExportsOutcome {
    let mut outcome = ObjectExportsOutcome { emitted: false, unenumerable: false };
    let settings = is_settings_object(obj);
    for prop in &obj.properties {
        let entry = match prop {
            ObjectPropertyKind::MethodProperty(prop) => {
                property_key_name(&prop.key).map(|name| (name, ExportKind::Function, None, None))
            }
            ObjectPropertyKind::ObjectProperty(prop) => property_key_name(&prop.key).map(|name| {
                let (kind, local) = cjs_value_export(&name, prop.value.get_inner_expression(), shadowed);
                (name, kind, local, cjs_binding_value(&prop.value))
            }),
            ObjectPropertyKind::SpreadProperty(_) => None,
        };
        let Some((name, kind, local, binding)) = entry else {
            outcome.unenumerable = true;
            cjs.incomplete = true;
            // A later spread or computed key can replace the names before it.
            cjs.values.retain(|_, value| matches!(value, CjsValue::ToolKey));
            continue;
        };
        if name == "__esModule" {
            continue;
        }
        if !cjs.exports.iter().any(|existing| existing.name == name && !existing.is_type_only) {
            let is_require = matches!(kind, ExportKind::ReExport { .. });
            let tool_key = (settings && !is_require).then_some(CjsValue::ToolKey);
            cjs.record_value(&name, binding.or(tool_key));
            cjs.exports.push(Export { name, local, kind, line, is_type_only: false, is_require });
            outcome.emitted = true;
        } else {
            cjs.record_value(&name, None);
        }
    }
    outcome
}

fn record_named_cjs_export(name: String, rhs: &Expression<'_>, line: u32, shadowed: &ShadowedCjs, cjs: &mut CjsExportState) {
    let is_stub = is_void_zero(rhs);
    let (kind, local) = cjs_value_export(&name, rhs, shadowed);
    let is_require = matches!(kind, ExportKind::ReExport { .. });
    if let Some(existing) = cjs.exports.iter_mut().find(|existing| existing.name == name && !existing.is_type_only) {
        if cjs.stubs.contains(&name) && !is_stub {
            existing.local = local;
            existing.kind = kind;
            existing.line = line;
            existing.is_require = is_require;
            cjs.stubs.remove(&name);
            cjs.record_value(&name, cjs_binding_value(rhs));
        } else {
            cjs.record_value(&name, None);
        }
        return;
    }
    if is_stub {
        cjs.stubs.insert(name.clone());
    }
    cjs.record_value(&name, cjs_binding_value(rhs));
    cjs.exports.push(Export { name, local, kind, line, is_type_only: false, is_require });
}
