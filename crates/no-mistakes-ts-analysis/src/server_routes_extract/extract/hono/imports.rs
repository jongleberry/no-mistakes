use super::super::helpers::{const_string, module_export_name};
use super::builders::{lookup, Callable};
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
            let source = import.source.value.as_str().unwrap_or_default();
            let hono = source.starts_with("hono/") || source.starts_with("@hono/");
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
                        &spec.local
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) if hono => {
                        self.namespaces.insert(spec.local.name.to_string());
                        continue;
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                        self.value_namespaces.insert(spec.local.name.to_string());
                        continue;
                    }
                    _ => continue,
                };
                if hono {
                    self.factories.insert(local.name.to_string());
                }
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
    pub(super) fn hono_factory(&self, call: &oxc_ast::ast::CallExpression<'_>) -> bool {
        let (name, imports) = match call.callee.get_inner_expression() {
            Expression::Identifier(id) => (id.name.as_str(), &self.hono.factories),
            callee => {
                let Some(member) = callee.as_member_expression() else {
                    return false;
                };
                let Expression::Identifier(id) = member.object().get_inner_expression() else {
                    return false;
                };
                (id.name.as_str(), &self.hono.namespaces)
            }
        };
        self.const_strings.is_unbound(name) && imports.contains(name)
    }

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
        // Refresh direct exports after hoisting and assignment tracking.
        for (name, value) in &mut self.facts.hono_exports {
            let local = match name.as_str() {
                "default" => self.hono.default_function.as_deref().unwrap_or(name),
                _ => name,
            };
            if let Some(function) = self.const_strings.callable_export(local) {
                *value = function.clone();
            }
        }
        for (export, local) in &self.facts.exports {
            let value = if let Some(function) = self.const_strings.callable_export(local) {
                function.clone()
            } else if self.named_handler_query_params.contains_key(local) {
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
        let constants = lookup(Some(&self.const_strings.constants));
        let value = match decl {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                self.hono.default_function = function.id.as_ref().map(|id| id.name.to_string());
                Callable::function(function, &constants).export()
            }
            _ => match decl.as_expression().map(Expression::get_inner_expression) {
                Some(Expression::FunctionExpression(function)) => {
                    Callable::function(function, &constants).export()
                }
                Some(Expression::ArrowFunctionExpression(arrow)) => {
                    Callable::arrow(arrow, &constants).export()
                }
                _ => {
                    let Some(path) = decl.as_expression().and_then(const_string) else {
                        return;
                    };
                    HonoExport::Path(path)
                }
            },
        };
        self.facts.hono_exports.insert("default".into(), value);
    }
}

use oxc_ast::ast::{Argument, CallExpression};

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn path_builder(
        &self,
        call: &CallExpression<'_>,
    ) -> bool {
        let oxc_ast::ast::Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return false;
        };
        let name = id.name.as_str();
        matches!(
            self.const_strings.callable_export(name),
            Some(HonoExport::PathBuilder(_))
        ) || (name == "String"
            && self.const_strings.is_unbound(name)
            && !self.hono.value_imports.contains(name))
    }

    pub(super) fn handler_first(&self, args: &[Argument<'_>], method: &str) -> bool {
        match args.first() {
            Some(Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_)) => true,
            Some(Argument::CallExpression(call)) => {
                self.hono_factory(call) || (method == "use" && !self.path_builder(call))
            }
            Some(Argument::Identifier(id)) => {
                let name = id.name.as_str();
                self.const_strings.is_handler(name)
                    || (self.const_strings.is_unbound(name)
                        && (self.hono.value_imports.contains(name)
                            || self.named_handler_query_params.contains_key(name)))
            }
            Some(Argument::StaticMemberExpression(_)) => method == "use" && args.len() == 1,
            _ => false,
        }
    }
}
