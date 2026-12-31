use oxc_ast::ast::{Argument, Expression, StaticMemberExpression};

impl super::ClientHttpVisitor<'_> {
    pub(super) fn client_module_expr(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::CallExpression(call) => match &call.callee {
                // The standalone syntax-only rule has no reference IDs.
                Expression::Identifier(id)
                    if id.name == "require" && id.reference_id.get().is_none() =>
                {
                    !self.is_shadowed_name("require")
                        && matches!(call.arguments.as_slice(), [Argument::StringLiteral(source)]
                        if is_client_http_module(&no_mistakes_core::ast::js_literal(source)))
                }
                Expression::Identifier(id) if id.name == "require" => {
                    (self.requires.resolve(expr).is_some() || self.declared_loader(id).is_some())
                        && matches!(call.arguments.as_slice(), [Argument::StringLiteral(source)]
                        if is_client_http_module(&no_mistakes_core::ast::js_literal(source)))
                }
                Expression::Identifier(id) if is_commonjs_interop_wrapper(id.name.as_str()) => call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .is_some_and(|arg| self.client_module_expr(arg)),
                Expression::StaticMemberExpression(member) => {
                    self.client_module_member_expr(member)
                }
                _ => false,
            },
            Expression::StaticMemberExpression(member) => self.client_module_member_expr(member),
            _ => false,
        }
    }

    pub(super) fn client_module_member_expr(&self, member: &StaticMemberExpression<'_>) -> bool {
        matches!(
            member.property.name.as_str(),
            "create" | "default" | "extend"
        ) && self.client_module_expr(&member.object)
    }
}

pub(super) fn is_client_factory_member(name: &str) -> bool {
    matches!(name, "create" | "extend")
}

pub(super) fn is_commonjs_interop_wrapper(name: &str) -> bool {
    matches!(
        name,
        "__importDefault" | "__importStar" | "_interopRequireDefault" | "_interopRequireWildcard"
    )
}

pub(super) fn is_client_named_binding(source: &str, name: &str) -> bool {
    match source {
        "@playwright/test" => name == "request",
        _ => is_client_http_module(source) && name == "default",
    }
}

pub(super) fn is_client_named_callee(source: &str, name: &str) -> bool {
    match source {
        "undici" => [
            "connect", "fetch", "pipeline", "request", "stream", "upgrade",
        ]
        .contains(&name),
        "http" | "https" | "node:http" | "node:https" => name == "request",
        "axios" | "got" | "ky" | "superagent" | "supertest" => name == "request",
        _ => false,
    }
}

pub(super) fn is_client_http_module(source: &str) -> bool {
    no_mistakes_core::server_routes::is_client_http_module(source)
}
