use super::{helpers::binding_name, ServerRouteVisitor};
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::{Expression, Statement, VariableDeclarationKind};

impl ServerRouteVisitor<'_> {
    // Qualify same-named routers while visitor ranges are known.
    fn finish_factory(
        &mut self,
        name: &str,
        body: &[Statement<'_>],
        start: (usize, usize, usize),
        synchronous: bool,
        no_params: bool,
    ) {
        let (routes, paths, mounts) = start;
        let (returned, setup) = match body.split_last() {
            Some((Statement::ReturnStatement(ret), setup)) => (ret.argument.as_ref(), setup),
            _ => (None, body),
        };
        let straight = synchronous
            && setup.iter().all(|stmt| {
                matches!(
                    stmt,
                    Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
                )
            });
        if straight && no_params && setup.is_empty() {
            if let Some(expr) = returned {
                self.returned_router(name, expr);
            }
        }
        for stmt in setup {
            let Statement::VariableDeclaration(vars) = stmt else {
                continue;
            };
            for decl in &vars.declarations {
                let Some(local) = binding_name(&decl.id) else {
                    continue;
                };
                let Some(init) = &decl.init else { continue };
                let Some(binding) = self.binding_from_expr(init) else {
                    continue;
                };
                if binding.framework != Framework::Express
                    || !matches!(init, Expression::CallExpression(_))
                {
                    continue;
                }
                let proven = straight
                    && vars.kind == VariableDeclarationKind::Const
                    && returned.is_some_and(|expr| expr.is_specific_id(local.as_str()));
                let key = format!("#express:{name}:{local}");
                self.facts.bindings.insert(key.clone(), binding);
                // A bootstrap function is not a mount. Defer suppression until
                // a use() call actually consumes this function's result.
                let factory = self
                    .facts
                    .express_factories
                    .entry(name.to_owned())
                    .or_default();
                factory.routers.push(key.clone());
                if proven {
                    factory.returned = Some(key.clone());
                }
                let facts = &mut self.facts;
                for site in facts.routes[routes..].iter_mut().chain(
                    facts.express_paths[paths..]
                        .iter_mut()
                        .map(|(_, site)| site),
                ) {
                    if site.binding == local {
                        site.binding.clone_from(&key);
                    }
                }
                for mount in &mut facts.mounts[mounts..] {
                    if mount.parent == local {
                        mount.parent.clone_from(&key);
                    }
                    if mount.child == local {
                        mount.child.clone_from(&key);
                    }
                }
            }
        }
    }

    fn returned_router(&mut self, name: &str, expr: &Expression<'_>) {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return;
        };
        let router = id.name.as_str();
        if self.const_strings.is_router(router) {
            let factory = self
                .facts
                .express_factories
                .entry(name.to_owned())
                .or_default();
            factory.returned = Some(router.to_owned());
            factory.routers.push(router.to_owned());
        }
    }

    fn factory_start(&self) -> (usize, usize, usize) {
        (
            self.facts.routes.len(),
            self.facts.express_paths.len(),
            self.facts.mounts.len(),
        )
    }
}

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn exported_factory(&self, function: &oxc_ast::ast::Function<'_>) -> Option<String> {
        let name = function.id.as_ref()?.name.as_str();
        self.facts
            .express_factories
            .contains_key(name)
            .then(|| name.to_owned())
    }

    pub(super) fn visit_default_export(
        &mut self,
        export: &oxc_ast::ast::ExportDefaultDeclaration<'a>,
    ) {
        if !self.const_strings.module_scope() {
            oxc_ast_visit::walk::walk_export_default_declaration(self, export);
            return;
        }
        self.hono_default(&export.declaration);
        let mut local = super::helpers::default_export_name(&export.declaration)
            .unwrap_or_else(|| "default".to_string());
        if let Some(expr) = export.declaration.as_expression() {
            self.bind_hono_chain(&local, expr);
        }
        oxc_ast_visit::walk::walk_export_default_declaration(self, export);
        if let oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) =
            &export.declaration
        {
            if let Some(factory) = self.exported_factory(f) {
                local = factory;
            }
        }
        self.facts.exports.insert("default".to_string(), local);
    }

    pub(super) fn visit_factory_function(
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
    pub(super) fn walk_factory_declarator(
        &mut self,
        decl: &oxc_ast::ast::VariableDeclarator<'a>,
        name: &str,
    ) {
        let start = self.factory_start();
        oxc_ast_visit::walk::walk_variable_declarator(self, decl);
        match &decl.init {
            Some(Expression::ArrowFunctionExpression(arrow)) => {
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
            Some(Expression::FunctionExpression(function)) => {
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
