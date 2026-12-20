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

fn push_default_export_dedup(out: &mut FileSymbols, name: String, line: u32, is_type_only: bool) {
    if out.exports.iter().any(|existing| existing.kind == ExportKind::Default) {
        return;
    }
    out.exports.push(Export {
        name,
        local: is_type_only.then(|| "default".to_string()),
        kind: ExportKind::Default,
        line,
        is_type_only,
        is_require: false,
    });
}
