fn push_require_pattern(pat: &BindingPattern<'_>, spec: &str, line: u32, out: &mut FileSymbols) {
    match pat {
        BindingPattern::BindingIdentifier(id) => out.imports.push(NamedImport {
            source: spec.to_string(),
            imported: "*".to_string(),
            local: id.name.as_str().to_string(),
            line,
            is_type_only: false,
            is_require: true,
        }),
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                let Some(imported) = property_key_name(&prop.key) else { continue };
                let Some(local) = binding_ident_name(&prop.value) else { continue };
                out.imports.push(NamedImport {
                    source: spec.to_string(),
                    imported,
                    local,
                    line,
                    is_type_only: false,
                    is_require: true,
                });
            }
            if let Some(local) = obj.rest.as_ref().and_then(|r| binding_ident_name(&r.argument)) {
                out.imports.push(NamedImport {
                    source: spec.to_string(),
                    imported: "*".to_string(),
                    local,
                    line,
                    is_type_only: false,
                    is_require: true,
                });
            }
        }
        _ => {}
    }
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    no_mistakes_ts_facts::ast::property_key_name(key).map(|name| name.into_owned())
}

fn binding_ident_name(pat: &BindingPattern<'_>) -> Option<String> {
    match pat {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str().to_string()),
        BindingPattern::AssignmentPattern(ap) => binding_ident_name(&ap.left),
        _ => None,
    }
}

fn expr_export_kind(expr: &Expression<'_>) -> ExportKind {
    match expr.get_inner_expression() {
        Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) => {
            ExportKind::Function
        }
        Expression::ClassExpression(_) => ExportKind::Class,
        _ => ExportKind::Const,
    }
}

fn aliased_local(name: &str, expr: &Expression<'_>) -> Option<String> {
    match expr.get_inner_expression() {
        Expression::Identifier(id) if id.name != name => Some(id.name.as_str().to_string()),
        _ => None,
    }
}

fn default_expr_name(expr: &Expression<'_>) -> String {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => id.name.as_str().to_string(),
        Expression::FunctionExpression(f) => default_export_name(f.id.as_ref().map(|id| id.name.as_str())),
        Expression::ClassExpression(c) => default_export_name(c.id.as_ref().map(|id| id.name.as_str())),
        _ => "default".to_string(),
    }
}

fn is_void_zero(expr: &Expression<'_>) -> bool {
    let Expression::UnaryExpression(unary) = expr.get_inner_expression() else {
        return false;
    };
    unary.operator == UnaryOperator::Void
        && matches!(
            unary.argument.get_inner_expression(),
            Expression::NumericLiteral(num) if num.value == 0.0
        )
}

#[derive(Default)]
struct CjsExportState {
    exports: Vec<Export>,
    stubs: HashSet<String>,
    exports_detached: bool,
    incomplete: bool,
    /// Another write may replace the recorded value of any name.
    overwritten: bool,
    values: HashMap<String, CjsValue>,
}

impl CjsExportState {
    fn mark_overwritten(&mut self) {
        self.incomplete = true;
        self.overwritten = true;
    }

    fn record_value(&mut self, name: &str, value: Option<CjsValue>) {
        match value {
            Some(value) => self.values.insert(name.to_string(), value),
            None => self.values.remove(name),
        };
    }
}

struct ObjectExportsOutcome {
    emitted: bool,
    unenumerable: bool,
}

enum CjsExportTarget {
    ModuleRoot,
    ExportsRoot,
    ModuleNamed(String),
    ExportsNamed(String),
}

fn classify_cjs_target(left: &AssignmentTarget<'_>, shadowed: &ShadowedCjs) -> Option<CjsExportTarget> {
    match left.as_simple_assignment_target()? {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(id)
            if id.name == "exports" && !shadowed.exports =>
        {
            Some(CjsExportTarget::ExportsRoot)
        }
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

fn classify_cjs_member(object: &Expression<'_>, prop: &str, shadowed: &ShadowedCjs) -> Option<CjsExportTarget> {
    if is_unshadowed_ident(object, "module", shadowed.module) && prop == "exports" {
        return Some(CjsExportTarget::ModuleRoot);
    }
    if is_unshadowed_ident(object, "exports", shadowed.exports) {
        return (prop != "__esModule").then(|| CjsExportTarget::ExportsNamed(prop.to_string()));
    }
    if is_unshadowed_module_exports(object, shadowed.module) {
        return (prop != "__esModule").then(|| CjsExportTarget::ModuleNamed(prop.to_string()));
    }
    None
}

fn push_default_export_dedup(exports: &mut Vec<Export>, name: String, line: u32, is_type_only: bool) {
    if exports.iter().any(|existing| existing.kind == ExportKind::Default) {
        return;
    }
    exports.push(Export {
        name,
        local: is_type_only.then(|| "default".to_string()),
        kind: ExportKind::Default,
        line,
        is_type_only,
        is_require: false,
    });
}
