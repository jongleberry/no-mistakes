use super::{Expression, ServerRouteVisitor};

impl<'a> ServerRouteVisitor<'a> {
    fn record_default_export(
        &mut self,
        export: &oxc_ast::ast::ExportDefaultDeclaration<'_>,
    ) -> String {
        use oxc_ast::ast::ExportDefaultDeclarationKind as DefaultExport;
        let params = match &export.declaration {
            DefaultExport::FunctionDeclaration(f) => Some(f.params.as_ref()),
            DefaultExport::ArrowFunctionExpression(f) => Some(f.params.as_ref()),
            _ => None,
        };
        self.facts.plugin_name = match &export.declaration {
            DefaultExport::FunctionDeclaration(f) => f.id.as_ref().map(|id| id.name.to_string()),
            _ => super::super::helpers::default_export_name(&export.declaration),
        };
        self.facts.plugin_receiver = params.and_then(super::super::fastify::receiver);
        self.hono_default(&export.declaration);
        let local = super::super::helpers::default_export_name(&export.declaration)
            .unwrap_or_else(|| "default".to_string());
        if let Some(expr) = export.declaration.as_expression() {
            self.plugin_wrapper(expr);
            self.bind_hono_chain(&local, expr);
        }
        local
    }

    pub(in crate::server_routes_extract::extract) fn exported_factory(
        &self,
        function: &oxc_ast::ast::Function<'_>,
    ) -> Option<String> {
        let name = function.id.as_ref()?.name.as_str();
        self.facts
            .express_factories
            .contains_key(name)
            .then(|| name.to_owned())
    }

    pub(in crate::server_routes_extract::extract) fn visit_default_export(
        &mut self,
        export: &oxc_ast::ast::ExportDefaultDeclaration<'a>,
    ) {
        if !self.const_strings.module_scope() {
            oxc_ast_visit::walk::walk_export_default_declaration(self, export);
            return;
        }
        let mut local = self.record_default_export(export);
        let start = self.factory_start();
        oxc_ast_visit::walk::walk_export_default_declaration(self, export);
        if let Some(expr) = export.declaration.as_expression() {
            self.finish_expression(&local, expr, start);
        }
        if let oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) =
            &export.declaration
        {
            if let Some(factory) = self.exported_factory(f) {
                local = factory;
            }
        }
        self.facts.exports.insert("default".to_string(), local);
    }

    pub(in crate::server_routes_extract::extract) fn visit_factory_function(
        &mut self,
        func: &oxc_ast::ast::Function<'a>,
        flags: oxc_semantic::ScopeFlags,
    ) {
        let start = self.factory_start();
        let module = self.const_strings.module_scope()
            && matches!(func.r#type, oxc_ast::ast::FunctionType::FunctionDeclaration);
        self.visit_bun_function(func, flags);
        if let (true, Some(body)) = (module, &func.body) {
            self.finish_factory(
                func.id.as_ref().map_or("default", |id| id.name.as_str()),
                &body.statements,
                start,
                !func.r#async && !func.generator,
                func.params.is_empty(),
            );
        }
    }
    pub(in crate::server_routes_extract::extract) fn walk_factory_declarator(
        &mut self,
        decl: &oxc_ast::ast::VariableDeclarator<'a>,
        name: &str,
    ) {
        let start = self.factory_start();
        oxc_ast_visit::walk::walk_variable_declarator(self, decl);
        let Some(expr) = &decl.init else { return };
        if self.const_strings.module_scope() {
            self.finish_expression(name, expr, start);
        } else {
            let key = format!("#factory:{}:{name}", decl.span.start);
            self.finish_expression(&key, expr, start);
            if self.facts.express_factories.contains_key(&key) {
                self.const_strings.factory(name, key);
            }
        }
    }
    fn finish_expression(
        &mut self,
        name: &str,
        expr: &Expression<'_>,
        start: (usize, usize, usize),
    ) {
        match expr.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => {
                if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &arrow.body {
                    self.finish_factory(
                        name,
                        &body.statements,
                        start,
                        !arrow.r#async,
                        arrow.params.is_empty(),
                    );
                } else if !arrow.r#async && arrow.params.is_empty() {
                    self.returned_router(name, arrow.body.to_expression());
                }
            }
            Expression::FunctionExpression(function) => {
                if let Some(body) = &function.body {
                    self.finish_factory(
                        name,
                        &body.statements,
                        start,
                        !function.r#async && !function.generator,
                        function.params.is_empty(),
                    );
                }
            }
            _ => {}
        }
    }
}
