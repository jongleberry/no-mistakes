mod koa;
use super::{helpers::binding_name, ServerRouteVisitor};
use oxc_ast::ast::{
    ArrowFunctionBody, ExportDefaultDeclarationKind, Expression, FormalParameters, Statement,
    VariableDeclarator,
};
use std::collections::HashMap;

struct HandlerShape<'a> {
    params: &'a FormalParameters<'a>,
    body: HandlerBody<'a>,
}

#[derive(Clone, Copy)]
enum HandlerBody<'a> {
    Statements(&'a [Statement<'a>]),
    Expression(&'a Expression<'a>),
}

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn visit_with_named_handlers(&mut self, program: &'a oxc_ast::ast::Program<'a>) {
        self.hono.collect_factories(program);
        koa::collect_local_routers(program, &mut self.koa_router_names);
        let mut handlers: HashMap<String, HandlerShape<'a>> = HashMap::new();
        for statement in &program.body {
            if let Statement::ExpressionStatement(expr) = statement {
                use oxc_span::GetSpan;
                self.direct_statements
                    .insert(expr.expression.get_inner_expression().span());
            }
            self.collect_named_handler_bodies(statement, &mut handlers);
        }
        self.index_plugins(program, handlers.iter().map(|(name, h)| (name, h.params)));
        self.compute_named_handler_query_params(&handlers);
        oxc_ast_visit::Visit::visit_program(self, program);
        if self.facts.plugin_name.is_none() {
            self.facts.plugin_name = self.facts.exports.get("default").cloned();
        }
        self.resolve_plugin_exports(program);
        self.retain_registering_helpers();
        if let Some(key) = self
            .facts
            .plugin_name
            .as_ref()
            .and_then(|n| self.facts.plugin_functions.get(n))
        {
            self.facts.plugin_receiver = Some(key.clone());
        }
    }

    fn collect_named_handler_bodies(
        &mut self,
        statement: &'a Statement<'a>,
        handlers: &mut HashMap<String, HandlerShape<'a>>,
    ) {
        match statement {
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                self.record_named_exports(
                    &export.specifiers,
                    Some(&no_mistakes_ts_facts::ast::js_literal(&export.source)),
                );
            }
            Statement::FunctionDeclaration(function) => {
                if let (Some(id), Some(body)) = (&function.id, &function.body) {
                    handlers.insert(
                        id.name.to_string(),
                        HandlerShape {
                            params: &function.params,
                            body: HandlerBody::Statements(&body.statements),
                        },
                    );
                }
            }
            Statement::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    self.collect_named_handler_from_declarator(declarator, handlers);
                }
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                oxc_ast::ast::Declaration::FunctionDeclaration(function) => {
                    if let (Some(id), Some(body)) = (&function.id, &function.body) {
                        self.facts.hono_exports.insert(
                            id.name.to_string(),
                            crate::server_routes_extract::model::HonoExport::from_function(
                                function,
                            ),
                        );
                        handlers.insert(
                            id.name.to_string(),
                            HandlerShape {
                                params: &function.params,
                                body: HandlerBody::Statements(&body.statements),
                            },
                        );
                    }
                }
                oxc_ast::ast::Declaration::VariableDeclaration(declaration) => {
                    for declarator in &declaration.declarations {
                        self.collect_named_handler_from_declarator(declarator, handlers);
                    }
                }
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                    &export.declaration
                {
                    if let Some(id) = &function.id {
                        if let Some(body) = &function.body {
                            handlers.insert(
                                id.name.to_string(),
                                HandlerShape {
                                    params: &function.params,
                                    body: HandlerBody::Statements(&body.statements),
                                },
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn collect_named_handler_from_declarator(
        &mut self,
        declarator: &'a VariableDeclarator<'a>,
        handlers: &mut HashMap<String, HandlerShape<'a>>,
    ) {
        let Some(name) = binding_name(&declarator.id) else {
            return;
        };
        let Some(init) = &declarator.init else {
            return;
        };
        let handler = match self.hono.handler(init).unwrap_or(init) {
            Expression::ArrowFunctionExpression(arrow) => {
                let body = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => {
                        HandlerBody::Statements(&body.statements)
                    }
                    _ => HandlerBody::Expression(arrow.body.to_expression()),
                };
                Some(HandlerShape {
                    params: &arrow.params,
                    body,
                })
            }
            Expression::FunctionExpression(function) => {
                function.body.as_ref().map(|body| HandlerShape {
                    params: &function.params,
                    body: HandlerBody::Statements(&body.statements),
                })
            }
            _ => None,
        };
        if let Some(handler) = handler {
            handlers.insert(name, handler);
        }
    }

    fn compute_named_handler_query_params(&mut self, handlers: &HashMap<String, HandlerShape<'a>>) {
        if handlers.is_empty() {
            return;
        }
        for name in handlers.keys() {
            self.named_handler_query_params
                .entry(name.clone())
                .or_default();
        }

        let mut remaining_budget = handlers.len().saturating_add(1);
        while remaining_budget > 0 {
            remaining_budget -= 1;
            let prior = self.named_handler_query_params.clone();
            let mut next = prior.clone();
            let mut changed = false;

            for (name, handler) in handlers {
                let params = match handler.body {
                    HandlerBody::Statements(body) => {
                        self.query_params_from_function(handler.params, body, &prior)
                    }
                    HandlerBody::Expression(expression) => {
                        self.query_params_from_expression_body(handler.params, expression, &prior)
                    }
                };
                if prior.get(name) != Some(&params) {
                    changed = true;
                }
                next.insert(name.clone(), params);
            }

            if !changed {
                break;
            }
            self.named_handler_query_params = next;
        }
    }
}
