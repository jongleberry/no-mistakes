use super::super::helpers::{const_string, module_export_name};
use super::{HonoState, ServerRouteVisitor};
use crate::server_routes_extract::model::HonoExport;
use oxc_ast::ast::{
    ExportDefaultDeclarationKind, Expression, ImportDeclarationSpecifier, ImportOrExportKind,
    Program, Statement,
};

impl HonoState {
    pub(in crate::server_routes_extract::extract) fn collect_factories(
        &mut self,
        program: &Program<'_>,
    ) {
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind != ImportOrExportKind::Value {
                continue;
            }
            for specifier in import.specifiers.iter().flatten() {
                let local = match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => &spec.local,
                    ImportDeclarationSpecifier::ImportSpecifier(spec)
                        if spec.import_kind == ImportOrExportKind::Value =>
                    {
                        if import.source.value == "hono/factory"
                            && module_export_name(&spec.imported) == "createMiddleware"
                        {
                            self.middleware.insert(spec.local.name.to_string());
                        }
                        if matches!(
                            (
                                import.source.value.as_str().unwrap_or_default(),
                                module_export_name(&spec.imported).as_str()
                            ),
                            ("hono/validator", "validator")
                                | ("hono/cors", "cors")
                                | ("hono/logger", "logger")
                                | ("hono/factory", "createMiddleware")
                        ) {
                            self.factories.insert(spec.local.name.to_string());
                        }
                        &spec.local
                    }
                    _ => continue,
                };
                self.value_imports.insert(local.name.to_string());
            }
        }
    }

    pub(in crate::server_routes_extract::extract) fn handler<'a>(
        &self,
        init: &'a Expression<'a>,
    ) -> Option<&'a Expression<'a>> {
        let Expression::CallExpression(call) = init else {
            return None;
        };
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        if !self.middleware.contains(id.name.as_str()) {
            return None;
        }
        call.arguments.first()?.as_expression()
    }
}

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn record_named_exports(
        &mut self,
        specifiers: &[oxc_ast::ast::ExportSpecifier<'_>],
        source: Option<&str>,
    ) {
        for spec in specifiers {
            if spec.export_kind != ImportOrExportKind::Value {
                continue;
            }
            let exported = module_export_name(&spec.exported);
            let local = module_export_name(&spec.local);
            if let Some(source) = source {
                self.facts
                    .reexports
                    .insert(exported, (source.to_owned(), local));
            } else {
                self.facts.exports.insert(exported, local);
            }
        }
    }

    pub(in crate::server_routes_extract::extract) fn record_hono_exports(&mut self) {
        for (export, local) in &self.facts.exports {
            let value = if self.named_handler_query_params.contains_key(local) {
                HonoExport::Handler
            } else if let Some(path) = self.const_strings.get(local) {
                HonoExport::Path(path)
            } else {
                continue;
            };
            self.facts.hono_exports.insert(export.clone(), value);
        }
    }

    pub(in crate::server_routes_extract::extract) fn hono_default(
        &mut self,
        decl: &ExportDefaultDeclarationKind<'_>,
    ) {
        let value = match decl {
            ExportDefaultDeclarationKind::FunctionDeclaration(_)
            | ExportDefaultDeclarationKind::FunctionExpression(_)
            | ExportDefaultDeclarationKind::ArrowFunctionExpression(_) => HonoExport::Handler,
            _ => {
                let Some(path) = decl.as_expression().and_then(const_string) else {
                    return;
                };
                HonoExport::Path(path)
            }
        };
        self.facts.hono_exports.insert("default".into(), value);
    }
}
