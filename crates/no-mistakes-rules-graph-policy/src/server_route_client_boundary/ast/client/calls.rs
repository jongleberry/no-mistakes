use super::{is_client_method_name, modules::is_client_named_callee, ClientHttpVisitor};
use oxc_ast::ast::{Expression, MemberExpression};

impl ClientHttpVisitor<'_> {
    pub(super) fn client_call_expr(&self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                self.is_client_callee_name(name) || self.is_client_name(name)
            }
            Expression::ParenthesizedExpression(expr) => self.client_call_expr(&expr.expression),
            _ => expr
                .as_member_expression()
                .is_some_and(|member| self.client_call_member(member)),
        }
    }

    fn client_call_member(&self, member: &MemberExpression<'_>) -> bool {
        no_mistakes_core::ast::member_property_name(member).is_some_and(|name| {
            is_client_method_name(&name) || is_client_named_callee("undici", &name)
        }) && self.client_expr(member.object())
    }
}

impl ClientHttpVisitor<'_> {
    pub(super) fn record_call(&mut self, call: &oxc_ast::ast::CallExpression<'_>) {
        self.created_client |= self.client_factory_method_expr(&call.callee)
            || matches!(call.callee.get_inner_expression(), Expression::Identifier(id)
                if self.is_client_factory_callee_name(&id.name));
        let line =
            || no_mistakes_core::codebase::ts_source::line_number(self.source, call.span.start);
        if let Some(http) = self.fetch_call(call) {
            if http {
                self.lines.push(line());
            }
        } else if self.client_call_expr(&call.callee) {
            if self.uncertain_expr(&call.callee) {
                self.unresolved
                    .push((line(), "receiver may be an HTTP client".into()));
            } else {
                self.lines.push(line());
            }
        } else if let Some((source, name, kind)) = self.required_client(&call.callee) {
            self.required.push((line(), source, name, kind));
        } else if let Some(origins) = self.pending_client(&call.callee) {
            let line = line();
            self.pending
                .extend(origins.into_iter().map(|(name, kind)| (line, name, kind)));
        }
    }
}

impl ClientHttpVisitor<'_> {
    fn required_client(
        &self,
        callee: &Expression<'_>,
    ) -> Option<(String, String, super::ClientKind)> {
        let member = callee.get_inner_expression().as_member_expression()?;
        let method = no_mistakes_core::ast::member_property_name(member)?;
        if !is_client_method_name(&method) {
            return None;
        }
        let object = member.object().get_inner_expression();
        let resolve = |expr| {
            self.requires
                .resolve_with(expr, |id| self.declared_loader(id))
        };
        let (source, mut name, kind, certain) =
            if let Some((source, name, certain)) = resolve(object) {
                (source, name, super::ClientKind::Client, certain)
            } else if let Expression::CallExpression(call) = object {
                let (source, name, certain) = resolve(&call.callee)?;
                (source, name, super::ClientKind::Factory, certain)
            } else {
                return None;
            };
        if name == "*" {
            name = "default".into();
        }
        Some((
            source,
            name,
            if certain {
                kind
            } else {
                super::ClientKind::Uncertain
            },
        ))
    }
}

impl ClientHttpVisitor<'_> {
    pub(super) fn index_fetch_urls(&mut self, program: &oxc_ast::ast::Program<'_>) {
        let Some(boundary) = self.boundary else {
            return;
        };
        let globals = boundary.scope.root_unresolved_references();
        if globals.contains_key("fetch") || globals.contains_key("globalThis") {
            let mut urls = Box::new(no_mistakes_core::fetch::visitor::FetchVisitor::new(
                self.source,
                "",
                false,
                false,
            ));
            urls.index_url_constants(program, boundary.scope);
            self.fetch_urls = Some(urls);
        }
    }

    // A local fetch can itself be a known client import. Decide these two
    // call forms before consulting the broader client import evidence.
    fn fetch_call(&self, call: &oxc_ast::ast::CallExpression<'_>) -> Option<bool> {
        let root = match call.callee.get_inner_expression() {
            Expression::Identifier(id) if id.name == "fetch" => id,
            expr => {
                let member = expr.as_member_expression()?;
                let Expression::Identifier(id) = member.object().get_inner_expression() else {
                    return None;
                };
                if id.name != "globalThis"
                    || no_mistakes_core::ast::member_property_name(member).as_deref()
                        != Some("fetch")
                {
                    return None;
                }
                id
            }
        };
        let global = self
            .boundary
            .zip(root.reference_id.get())
            .is_some_and(|(facts, id)| facts.scope.get_reference(id).symbol_id().is_none());
        Some(
            global
                && self
                    .fetch_urls
                    .as_ref()
                    .and_then(|urls| urls.static_url(&call.arguments))
                    .and_then(|text| url::Url::parse(&text).ok())
                    .is_some_and(|url| matches!(url.scheme(), "http" | "https")),
        )
    }
}
