fn process_cjs_export_statement(
    expr_stmt: &oxc_ast::ast::ExpressionStatement<'_>,
    source: &str,
    shadowed: &ShadowedCjs,
    cjs: &mut CjsExportState,
) {
    let mut current = expr_stmt.expression.get_inner_expression();
    if let Expression::CallExpression(call) = current {
        if is_incomplete_cjs_call(call, shadowed, cjs.exports_detached) {
            cjs.incomplete = true;
        }
        return;
    }
    let mut targets = Vec::new();
    while let Expression::AssignmentExpression(assign) = current {
        if assign.operator != AssignmentOperator::Assign {
            if targets_active_cjs(&assign.left, shadowed, cjs.exports_detached) {
                cjs.incomplete = true;
            }
            return;
        }
        let line = byte_offset_to_line(source, assign.span.start as usize);
        match classify_cjs_target(&assign.left, shadowed) {
            Some(target) => targets.push((target, line)),
            None if is_unenumerable_cjs_target(&assign.left, shadowed, cjs.exports_detached) => {
                cjs.incomplete = true;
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
        (Some(line), true) => {
            cjs.exports.clear();
            cjs.stubs.clear();
            cjs.exports_detached = false;
            record_module_exports(rhs, line, shadowed, cjs);
        }
        (Some(_), false) if is_unshadowed_ident(rhs, "exports", shadowed.exports) => {
            if cjs.exports_detached {
                cjs.exports.clear();
                cjs.stubs.clear();
                cjs.exports_detached = false;
                cjs.incomplete = true;
            }
        }
        (Some(line), false) => {
            cjs.exports.clear();
            cjs.stubs.clear();
            cjs.exports_detached = true;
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
    for prop in &obj.properties {
        let entry = match prop {
            ObjectPropertyKind::MethodProperty(prop) => {
                property_key_name(&prop.key).map(|name| (name, ExportKind::Function, None))
            }
            ObjectPropertyKind::ObjectProperty(prop) => property_key_name(&prop.key).map(|name| {
                let (kind, local) = cjs_value_export(&name, prop.value.get_inner_expression(), shadowed);
                (name, kind, local)
            }),
            ObjectPropertyKind::SpreadProperty(_) => None,
        };
        let Some((name, kind, local)) = entry else {
            outcome.unenumerable = true;
            cjs.incomplete = true;
            continue;
        };
        if name == "__esModule" {
            continue;
        }
        if !cjs.exports.iter().any(|existing| existing.name == name && !existing.is_type_only) {
            let is_require = matches!(kind, ExportKind::ReExport { .. });
            cjs.exports.push(Export { name, local, kind, line, is_type_only: false, is_require });
            outcome.emitted = true;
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
        }
        return;
    }
    if is_stub {
        cjs.stubs.insert(name.clone());
    }
    cjs.exports.push(Export { name, local, kind, line, is_type_only: false, is_require });
}
