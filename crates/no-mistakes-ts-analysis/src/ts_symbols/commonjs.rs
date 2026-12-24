#[derive(Default)]
struct ShadowedCjs {
    exports: bool,
    module: bool,
    require: bool,
}

impl ShadowedCjs {
    fn record_name(&mut self, name: &str) {
        match name {
            "exports" => self.exports = true,
            "module" => self.module = true,
            "require" => self.require = true,
            _ => {}
        }
    }

    fn record_binding(&mut self, pat: &BindingPattern<'_>) {
        match pat {
            BindingPattern::BindingIdentifier(id) => self.record_name(id.name.as_str()),
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    self.record_binding(&prop.value);
                }
                if let Some(rest) = &obj.rest {
                    self.record_binding(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(arr) => {
                for elem in arr.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                    self.record_binding(elem);
                }
                if let Some(rest) = &arr.rest {
                    self.record_binding(&rest.argument);
                }
            }
            BindingPattern::AssignmentPattern(ap) => self.record_binding(&ap.left),
        }
    }
}

fn collect_shadowed_cjs(program: &Program<'_>) -> ShadowedCjs {
    let mut shadowed = ShadowedCjs::default();
    for stmt in &program.body {
        match stmt {
            Statement::VariableDeclaration(var) => {
                for decl in &var.declarations {
                    shadowed.record_binding(&decl.id);
                }
            }
            Statement::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    shadowed.record_name(id.name.as_str());
                }
            }
            Statement::ClassDeclaration(cls) => {
                if let Some(id) = &cls.id {
                    shadowed.record_name(id.name.as_str());
                }
            }
            Statement::ImportDeclaration(import) => {
                if let Some(specs) = &import.specifiers {
                    for spec in specs {
                        shadowed.record_name(spec.local().name.as_str());
                    }
                }
            }
            Statement::TSImportEqualsDeclaration(decl) => {
                shadowed.record_name(decl.id.name.as_str());
            }
            Statement::ExportDeclaration(export) => record_export_decl_names(&export.declaration, &mut shadowed),
            _ => {}
        }
    }
    shadowed
}

fn record_export_decl_names(decl: &Declaration<'_>, shadowed: &mut ShadowedCjs) {
    match decl {
        Declaration::VariableDeclaration(var) => {
            for item in &var.declarations {
                shadowed.record_binding(&item.id);
            }
        }
        Declaration::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                shadowed.record_name(id.name.as_str());
            }
        }
        Declaration::ClassDeclaration(cls) => {
            if let Some(id) = &cls.id {
                shadowed.record_name(id.name.as_str());
            }
        }
        Declaration::TSImportEqualsDeclaration(decl) => shadowed.record_name(decl.id.name.as_str()),
        _ => {}
    }
}

fn require_call_specifier<'a>(expr: &'a Expression<'a>) -> Option<String> {
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
        return None;
    };
    if callee.name != "require" || call.arguments.len() != 1 {
        return None;
    }
    static_string_expr(call.arguments[0].as_expression()?)
}

fn require_member_source<'a>(expr: &'a Expression<'a>) -> Option<(String, String)> {
    let inner = expr.get_inner_expression();
    if let Some(spec) = require_call_specifier(inner) {
        return Some((spec, "*".to_string()));
    }
    match inner {
        Expression::StaticMemberExpression(member) => {
            let spec = require_call_specifier(&member.object)?;
            Some((spec, member.property.name.as_str().to_string()))
        }
        Expression::ComputedMemberExpression(member) => {
            let spec = require_call_specifier(&member.object)?;
            let prop = static_string_expr(&member.expression)?;
            Some((spec, prop))
        }
        _ => None,
    }
}

fn static_string_expr<'a>(expr: &'a Expression<'a>) -> Option<String> {
    match expr.get_inner_expression() {
        Expression::StringLiteral(lit) => {
            Some(no_mistakes_ts_facts::ast::js_literal(lit).into_owned())
        }
        Expression::TemplateLiteral(tpl) if tpl.expressions.is_empty() => tpl
            .quasis
            .first()
            .map(|q| no_mistakes_ts_facts::ast::template_quasi_text(q).into_owned()),
        _ => None,
    }
}

fn process_cjs_require_declaration(
    var: &VariableDeclaration<'_>,
    source: &str,
    shadowed: &ShadowedCjs,
    out: &mut FileSymbols,
) {
    if shadowed.require {
        return;
    }
    for decl in &var.declarations {
        let Some(init) = &decl.init else { continue };
        let Some((spec, imported)) = require_member_source(init) else {
            continue;
        };
        let line = byte_offset_to_line(source, decl.span.start as usize);
        if imported == "*" {
            push_require_pattern(&decl.id, &spec, line, out);
        } else if let BindingPattern::BindingIdentifier(id) = &decl.id {
            out.imports.push(NamedImport {
                source: spec,
                imported,
                local: id.name.as_str().to_string(),
                line,
                is_type_only: false,
                is_require: true,
            });
        }
    }
}

include!("commonjs_helpers.rs");
include!("commonjs_exports.rs");
include!("commonjs_incomplete.rs");
include!("export_forms.rs");
include!("module_reads.rs");
