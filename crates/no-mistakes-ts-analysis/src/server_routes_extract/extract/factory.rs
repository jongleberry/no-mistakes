use super::{helpers::binding_name, ServerRouteVisitor};
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::{Expression, Statement, VariableDeclarationKind};

impl ServerRouteVisitor<'_> {
    // Two factories commonly both call their local variable "router".
    // Qualify registrations while their visitor ranges are still known.
    fn finish_factory(
        &mut self,
        name: &str,
        body: &[Statement<'_>],
        start: (usize, usize, usize),
        synchronous: bool,
    ) {
        let (routes, paths, mounts) = start;
        let Some((Statement::ReturnStatement(ret), setup)) = body.split_last() else {
            return;
        };
        let straight = synchronous
            && setup.iter().all(|stmt| {
                matches!(
                    stmt,
                    Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
                )
            });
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
                    && ret
                        .argument
                        .as_ref()
                        .is_some_and(|expr| expr.is_specific_id(local.as_str()));
                let key = format!("#express:{name}:{local}");
                self.facts.bindings.insert(key.clone(), binding);
                if proven {
                    self.facts
                        .express_factories
                        .insert(name.to_owned(), key.clone());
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
                if !proven {
                    facts.unresolved_routers.insert(key);
                }
            }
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
        let module = self.const_strings.module_scope();
        self.visit_bun_function(func, flags);
        if let (true, Some(id), Some(body)) = (module, &func.id, &func.body) {
            self.finish_factory(
                id.name.as_str(),
                &body.statements,
                start,
                !func.r#async && !func.generator,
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
        if let Some(Expression::ArrowFunctionExpression(arrow)) = &decl.init {
            if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &arrow.body {
                self.finish_factory(name, &body.statements, start, !arrow.r#async);
            }
        }
    }
}
