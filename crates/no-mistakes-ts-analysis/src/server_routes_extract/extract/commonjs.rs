use crate::server_routes_extract::model::Binding;
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::{Argument, Expression};

pub(super) fn server_module_from_require<'a>(
    expr: &'a Expression<'a>,
) -> Option<std::borrow::Cow<'a, str>> {
    match expr {
        Expression::ParenthesizedExpression(expr) => server_module_from_require(&expr.expression),
        Expression::StaticMemberExpression(member) => {
            let source = server_module_from_require(&member.object)?;
            let property = member.property.name.as_str();
            (property == "default" || commonjs_property_is_framework(source.as_ref(), property))
                .then_some(source)
        }
        Expression::CallExpression(call) => match &call.callee {
            Expression::Identifier(id) if id.name.as_str() == "require" => {
                match call.arguments.first() {
                    Some(Argument::StringLiteral(value)) => {
                        Some(no_mistakes_ts_facts::ast::js_literal(value))
                    }
                    _ => None,
                }
            }
            Expression::Identifier(id) if is_commonjs_interop_wrapper(id.name.as_str()) => call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .and_then(server_module_from_require),
            _ => None,
        },
        _ => None,
    }
}

fn is_commonjs_interop_wrapper(name: &str) -> bool {
    matches!(
        name,
        "__importDefault" | "__importStar" | "_interopRequireDefault" | "_interopRequireWildcard"
    )
}

pub(super) fn commonjs_framework_binding(source: &str) -> Option<Binding> {
    let framework = match source {
        "express" => Framework::Express,
        "fastify" => Framework::Fastify,
        "hono" | "@hono/hono" => Framework::Hono,
        "@koa/router" | "koa-router" => Framework::KoaRouter,
        "koa-path-match" | "@koa/path-match" => Framework::KoaPathMatch,
        "@jongleberry/api-server" | "api-server" => Framework::ApiServer,
        _ => return None,
    };
    Some(Binding::new(framework, None))
}

pub(super) fn commonjs_property_is_framework(source: &str, key: &str) -> bool {
    const FRAMEWORK_PROPERTIES: &[(&str, &str)] = &[
        ("express", "Router"),
        ("fastify", "fastify"),
        ("fastify", "Fastify"),
        ("hono", "Hono"),
        ("@hono/hono", "Hono"),
        ("@koa/router", "Router"),
        ("koa-router", "Router"),
        ("koa-path-match", "default"),
        ("@koa/path-match", "default"),
        ("@jongleberry/api-server", "createApp"),
        ("api-server", "createApp"),
    ];
    FRAMEWORK_PROPERTIES.contains(&(source, key))
}

pub fn is_client_http_module(source: &str) -> bool {
    matches!(
        source,
        "axios"
            | "got"
            | "ky"
            | "supertest"
            | "superagent"
            | "undici"
            | "node-fetch"
            | "http"
            | "https"
            | "node:http"
            | "node:https"
            | "@playwright/test"
    )
}

mod forwarding;

impl super::ServerRouteVisitor<'_> {
    pub(super) fn record_commonjs_export(
        &mut self,
        assign: &oxc_ast::ast::AssignmentExpression<'_>,
    ) {
        let Some(member) = assign.left.as_member_expression() else {
            return;
        };
        if !member
            .object()
            .get_inner_expression()
            .is_specific_id("module")
        {
            return;
        }
        let property = no_mistakes_ts_facts::ast::member_property_name(member);
        if property.as_deref().is_some_and(|key| key != "exports") {
            return;
        }
        // An unknown property may replace the entire export.
        let direct = property.is_some()
            && assign.operator.is_assign()
            && self.direct_statements.contains(&assign.span);
        let value = assign.right.get_inner_expression();
        let function = direct
            && match value {
                Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) => true,
                Expression::Identifier(id) => self.const_strings.is_handler(id.name.as_str()),
                _ => false,
            };
        self.commonjs_function = function.then_some(assign.span);
        // A direct CommonJS re-export is evidence for filtered warnings only.
        self.facts.commonjs_forwards = direct
            .then(|| server_module_from_require(value))
            .flatten()
            .map(|source| vec![source.into_owned()]);
        self.facts.commonjs_export = match value {
            Expression::Identifier(id) if direct => Some(id.name.to_string()),
            _ => None,
        };
    }

    // A function export can wrap a router. Classify it after visiting the
    // entire file, before a parent-only query drops the child registrations.
    pub(super) fn classify_commonjs_middleware(&mut self, program: &oxc_ast::ast::Program<'_>) {
        let Some(function) = self.commonjs_function else {
            if let Some(name) = &self.facts.commonjs_export {
                self.facts.commonjs_forwards = forwarding::reexport(program, name, &self.facts);
            }
            return;
        };
        let forwards = forwarding::sources(program, function, &self.facts);
        self.facts.commonjs_middleware = forwards.is_none()
            && self.facts.routes.is_empty()
            && self.facts.mounts.is_empty()
            && self.facts.commonjs_mounts.is_empty();
        self.facts.commonjs_forwards = forwards;
    }

    pub(super) fn record_inline_require(&mut self, call: &oxc_ast::ast::CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let Expression::Identifier(parent) = &member.object else {
            return;
        };
        if member.property.name != "use" {
            return;
        }
        let Some((first, rest)) = call.arguments.split_first() else {
            return;
        };
        for arg in rest {
            let Argument::CallExpression(loader) = arg else {
                continue;
            };
            if !loader.callee.is_specific_id("require") {
                continue;
            }
            let [Argument::StringLiteral(source)] = loader.arguments.as_slice() else {
                self.warn_route(call.span.start, "Cannot resolve CommonJS mount source");
                continue;
            };
            let source = no_mistakes_ts_facts::ast::js_literal(source);
            if !source.starts_with("./") && !source.starts_with("../") {
                continue;
            }
            let prefix = match first {
                Argument::FunctionExpression(_) | Argument::ArrowFunctionExpression(_) => {
                    Some(String::new())
                }
                Argument::Identifier(id) if self.const_strings.is_handler(id.name.as_str()) => {
                    Some(String::new())
                }
                _ => self.literal_arg(first),
            };
            self.facts
                .commonjs_mounts
                .push(crate::server_routes_extract::model::CommonJsMount {
                    parent: parent.name.to_string(),
                    prefix,
                    source: source.into_owned(),
                    line: crate::text::line_number(self.source, call.span.start),
                });
        }
    }
}
